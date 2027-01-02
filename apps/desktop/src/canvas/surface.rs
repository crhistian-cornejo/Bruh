//! The surface as `CanvasPage.swift` draws it: the dots, the pieces with their names, what connects them and what is being
//! made. Everything is drawn here; nothing is a web page.
use crate::speech::tip::Named as _;
use super::{camera::View, gesture::{self, Drag}, handles, menus, view::{Paint, paint}, *};
use crate::{look::*, room::Room, scenery::beat, typing::catalog};
use bruh_core::board::{Board, Kind, Piece};
use std::{borrow::Cow, time::Duration};

/// A rectangle on the surface: x, y, wide, tall.
pub type Area = (f32, f32, f32, f32);

/// Where a piece is drawn, with what the hand is doing to it.
/// Borrowed unless the hand moves it: a page carries its whole source, and this is asked for each piece in every frame.
pub fn place<'a>(room: &Room, p: &'a Piece) -> Cow<'a, Piece> {
    match &room.parts.canvas.ui.drag {
        Some(Drag::Move { ids, dx, dy, moved: true, copy: false, .. }) if ids.contains(&p.id) => { let mut p = p.clone(); p.x += dx; p.y += dy; Cow::Owned(p) }
        Some(Drag::Resize { ids, now, moved: true, .. }) => match ids.iter().position(|id| *id == p.id) {
            Some(i) => { let mut p = p.clone(); (p.x, p.y, p.w, p.h) = now[i]; Cow::Owned(p) }
            None => Cow::Borrowed(p),
        },
        _ => Cow::Borrowed(p),
    }
}
pub fn rect(view: View, p: &Piece) -> Area { let (x, y) = view.screen(p.x, p.y); (x, y, p.w as f32 * view.z, p.h as f32 * view.z) }
/// Where the selected piece, or the element of it, is on the surface.
pub fn spot(room: &Room) -> Option<Area> {
    let s = room.parts.canvas.studio.as_ref()?;
    let pick = s.pick.as_ref()?;
    let piece = place(room, s.board.piece(&pick.piece)?);
    let view = room.parts.canvas.ui.camera.goal();
    if let Some(e) = pick.n.and_then(|n| room.parts.canvas.ui.shots.element(&piece.id, n)) {
        let (x, y) = view.screen(piece.x + e.x, piece.y + e.y);
        return Some((x, y, e.w as f32 * view.z, e.h as f32 * view.z));
    }
    Some(rect(view, &piece))
}
/// Where the line of a connection leaves and where it arrives, in the world.
pub fn ends(a: &Piece, b: &Piece) -> ((f64, f64), (f64, f64)) {
    ((a.x + a.w, a.y + a.h / 2.0), (b.x, b.y + (b.h / 2.0).min(if b.kind == Kind::Page { 300.0 } else { b.h / 2.0 })))
}
/// The curve between two points of the surface: its two handles.
pub fn curve(view: View, a: (f64, f64), b: (f64, f64)) -> [(f32, f32); 4] {
    let d = (40.0f64).max((b.0 - a.0).abs() * 0.45);
    [view.screen(a.0, a.1), view.screen(a.0 + d, a.1), view.screen(b.0 - d, b.1), view.screen(b.0, b.1)]
}
/// The curve of a connection. With another piece in the way it goes under it, so it is seen where it comes from.
pub fn wire(view: View, all: &[Cow<Piece>], from: &Piece, to: &Piece) -> [(f32, f32); 4] {
    let (a, b) = ends(from, to);
    let mut c = curve(view, a, b);
    let (top, low) = (a.1.min(b.1), a.1.max(b.1));
    let under = all.iter().filter(|p| p.id != from.id && p.id != to.id && p.x > a.0 && p.x + p.w < b.0 && p.y < low && p.y + p.h > top).map(|p| p.y + p.h).fold(f64::MIN, f64::max);
    if under > low {
        // The middle of the curve goes down three quarters of what its handles do.
        let down = ((under + 36.0 - low) / 0.75) as f32 * view.z;
        (c[1].1, c[2].1) = (c[1].1 + down, c[2].1 + down);
    }
    c
}
pub fn along(c: &[(f32, f32); 4], t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    let k = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    (c.iter().zip(k).map(|(p, k)| p.0 * k).sum(), c.iter().zip(k).map(|(p, k)| p.1 * k).sum())
}

fn stroke(window: &mut Window, origin: Point<Pixels>, c: &[(f32, f32); 4], width: f32, color: Hsla) {
    let at = |p: (f32, f32)| origin + point(px(p.0), px(p.1));
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(at(c[0]));
    path.cubic_bezier_to(at(c[3]), at(c[1]), at(c[2]));
    if let Ok(path) = path.build() { window.paint_path(path, color); }
}

fn dots(view: View, ink: Hsla, me: WeakEntity<Room>) -> impl IntoElement {
    // From afar they would be a grey cloth: they fade away as it is seen from further.
    let ink = Hsla { a: ink.a * ((view.z - 0.12) / 0.4).clamp(0.0, 1.0), ..ink };
    canvas(move |bounds, _, cx| {
        // Where the surface is, for the hand and for what is aimed at it.
        let _ = me.update(cx, |room, cx| if room.parts.canvas.ui.bounds != bounds { let first = room.parts.canvas.ui.bounds.size != bounds.size; room.parts.canvas.ui.bounds = bounds; if first { cx.notify(); } });
    }, move |b, _, window, _| {
        if ink.a <= 0.001 { return; }
        let step = view.z * if view.z < 0.35 { 96.0 } else if view.z < 0.8 { 48.0 } else { 24.0 };
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let mut y = view.y.rem_euclid(step);
        while y < h + 1.2 {
            let mut x = view.x.rem_euclid(step);
            while x < w + 1.2 {
                window.paint_quad(fill(Bounds::new(b.origin + point(px(x - 0.9), px(y - 0.9)), size(px(1.8), px(1.8))), ink).corner_radii(px(0.9)));
                x += step;
            }
            y += step;
        }
    }).absolute().inset_0()
}

/// The connections, the ways between screens and the line being pulled.
fn lines(room: &Room, view: View, p: Paint) -> impl IntoElement + use<> {
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let ui = &room.parts.canvas.ui;
    let by = |id: &str| s.board.piece(id).filter(|x| !x.hidden).map(|x| place(room, x));
    let all: Vec<Cow<Piece>> = s.board.pieces.iter().filter(|x| !x.hidden).map(|x| place(room, x)).collect();
    let wires: Vec<([(f32, f32); 4], bool)> = s.board.links.iter().filter_map(|w| { let (a, b) = (by(&w.from)?, by(&w.to)?); Some((wire(view, &all, &a, &b), s.busy(&b.id))) }).collect();
    let hops: Vec<([(f32, f32); 4], bool)> = s.board.hops.iter().filter_map(|h| {
        let (a, b) = (by(&h.from)?, by(&h.to)?);
        let near = s.pick.as_ref().is_some_and(|k| k.piece == h.from || k.piece == h.to);
        let from = (a.x + a.w, a.y + (a.h / 2.0).min(300.0));
        let to = (b.x - (5.0 / view.z) as f64, b.y + (b.h / 2.0).min(60.0));
        Some((curve(view, from, to), near))
    }).collect();
    let pulled = match &ui.drag { Some(Drag::Link { from, at, moved: true }) => by(from).map(|a| curve(view, (a.x + a.w, a.y + a.h / 2.0), view.world(at.0, at.1))), _ => None };
    let along_it = beat::turn(2.8);
    canvas(|_, _, _| {}, move |b, _, window, _| {
        for (c, busy) in &wires {
            stroke(window, b.origin, c, 1.6, p.soft.opacity(0.75));
            // A short stroke that runs along a connection into what is being made.
            if *busy {
                let t = crate::feel::curve(0.45, 0.05, 0.55, 0.95)(along_it);
                let mut path = PathBuilder::stroke(px(2.4));
                let at = |t: f32| { let q = along(c, t); b.origin + point(px(q.0), px(q.1)) };
                let (from, to) = ((t - 0.02).max(0.0), t.max(0.02));
                path.move_to(at(from));
                for k in 1..=6 { path.line_to(at(from + (to - from) * k as f32 / 6.0)); }
                if let Ok(path) = path.build() { window.paint_path(path, p.accent.opacity(0.75)); }
            }
        }
        for (c, near) in &hops {
            let ink = p.accent.opacity(if *near { 0.95 } else { 0.28 });
            stroke(window, b.origin, c, 1.4, ink);
            let end = b.origin + point(px(c[3].0), px(c[3].1));
            let mut tip = PathBuilder::fill();
            tip.move_to(end + point(px(5.0), px(0.0)));
            tip.line_to(end + point(px(-1.0), px(-4.0)));
            tip.line_to(end + point(px(-1.0), px(4.0)));
            tip.close();
            if let Ok(tip) = tip.build() { window.paint_path(tip, p.accent.opacity(if *near { 0.95 } else { 0.3 })); }
        }
        if let Some(c) = &pulled { stroke(window, b.origin, c, 1.6, p.accent); }
    }).absolute().inset_0()
}

/// What an empty frame says: what it is, and under it its shape.
fn blank(hint: String, form: String, wide: f32, p: Paint) -> Div {
    let size = (wide * 0.07).min(12.0);
    div().absolute().inset_0().flex().flex_col().items_center().justify_center().overflow_hidden().gap(px((wide * 0.02).min(5.0))).p(px((wide * 0.05).min(10.0)))
        .text_center().text_color(p.soft).when(size >= 2.0, |d| d.text_size(px(size))
            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.ink.opacity(0.75)).child(hint))
            .when(!form.is_empty(), |d| d.child(div().child(form))))
}

/// What is inside a piece.
fn inside(room: &Room, piece: &Piece, board: &Board, (wide, high): (f32, f32), view: View, p: Paint, me: &WeakEntity<Room>) -> Vec<AnyElement> {
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let folder = bruh_core::board::store::folder(&s.home, &board.id);
    let radius = 2.0;
    // As sharp as it is seen from here: nearer, it is read again.
    let picture = |name: &str, wide: f32| img(crate::shown::at(folder.join(name), wide, high)).size_full().rounded(px(radius)).object_fit(ObjectFit::Cover);
    match piece.kind {
        Kind::Text => {
            let size = 19.0 * view.z;
            let words = if piece.prompt.is_empty() { t!("Escribe una idea, un guion o el estilo que quieres").to_owned() } else { piece.prompt.clone() };
            vec![div().absolute().inset_0().overflow_hidden().py(px(18.0 * view.z)).px(px(20.0 * view.z)).when(size >= 1.5, |d| d.text_size(px(size)).line_height(px(size * 1.4)).child(words))
                .text_color(if piece.prompt.is_empty() { p.soft } else { p.ink }).into_any_element()]
        }
        Kind::Page => {
            let shots = &room.parts.canvas.ui.shots;
            let quick = shots.quick(&piece.id);
            if quick.is_some() || shots.picture(&piece.id).is_some() {
                // While it is resized it is not stretched: it is cut or left short, as it will be laid out again.
                let was = board.piece(&piece.id).filter(|x| x.w != piece.w || x.h != piece.h);
                let lay = |d: gpui::Img| d.absolute().top_0().left_0().w_full().map(|d| match was { Some(x) => d.h(px((x.h / x.w.max(1.0)) as f32 * wide)), None => d.h_full() }).rounded(px(radius)).object_fit(ObjectFit::Fill).into_any_element();
                let near = shots.patch(&piece.id).filter(|_| was.is_none()).map(|(part, image)| {
                    let (x, y, w, h) = part.at;
                    let z = view.z as f64;
                    img(image).absolute().left(px((x * z) as f32)).top(px((y * z) as f32)).w(px((w * z) as f32)).h(px((h * z) as f32)).object_fit(ObjectFit::Fill).into_any_element()
                });
                return quick.map(|q| lay(img(q))).into_iter().chain(shots.picture(&piece.id).map(|path| lay(img(crate::shown::at(path, wide, high))))).chain(near).collect();
            }
            if !piece.html.is_empty() { return vec![]; }
            let busy = s.busy(&piece.id) || s.coming.iter().any(|c| c.1 == piece.id);
            if busy { return vec![glow::outline(t!("Preparando el diseño").into(), wide, high, p, room.parts.canvas.ui.calm)]; }
            vec![blank(t!("Diseño vacío").into(), String::new(), wide, p).into_any_element()]
        }
        Kind::Film => {
            let strip: Vec<&String> = piece.shots.iter().filter_map(|shot| board.piece(&shot.piece).and_then(|c| c.poster.as_ref().or(if c.kind == Kind::Image { c.file.as_ref() } else { None }))).take(8).collect();
            let form = match piece.shots.len() { 0 => t!("Se montan uno detrás de otro").to_owned(), 1 => t!("1 clip").into(), n => tf!("{n} clips", n = n) };
            if strip.is_empty() { return vec![blank(t!("Conecta aquí tus vídeos").into(), form, wide, p).into_any_element()]; }
            let part = wide / strip.len() as f32;
            vec![div().absolute().inset_0().flex().gap(px(2.0 * view.z)).rounded(px(radius)).overflow_hidden().children(strip.into_iter().map(|n| div().flex_1().h_full().min_w_0().child(picture(n, part)))).into_any_element(),
                div().absolute().right(px(10.0 * view.z)).bottom(px(10.0 * view.z)).px(px(7.0 * view.z)).py(px(2.0 * view.z)).rounded(px(7.0 * view.z)).bg(black().opacity(0.55)).text_color(white())
                    .when(view.z > 0.2, |d| d.text_size(px(11.0 * view.z)).font_weight(FontWeight::SEMIBOLD).child(form)).into_any_element()]
        }
        _ => {
            // Its video, while it plays here or waits where it was stopped.
            let playing = room.parts.canvas.ui.film.inline.as_ref().filter(|(id, _)| *id == piece.id).map(|(_, r)| (r.shown.clone(), r.playing));
            if let Some((Some(shown), on)) = playing {
                let mut all = vec![img(shown).absolute().top_0().left_0().size_full().rounded(px(radius)).object_fit(ObjectFit::Cover).into_any_element()];
                all.push(play(view, piece, !on, me).into_any_element());
                return all;
            }
            let file = if piece.kind == Kind::Video { piece.poster.as_ref() } else { piece.file.as_ref() };
            let Some(file) = file.filter(|_| piece.file.is_some()) else {
                if piece.file.is_none() {
                    let hint = if piece.prompt.is_empty() { tf!("{kind} sin crear", kind = bruh_lang::tr(piece.kind.named())) } else { piece.prompt.chars().take(80).collect() };
                    let form = format!("{}{}", piece.ratio, if piece.kind == Kind::Video { format!(" · {} s", piece.seconds) } else { String::new() });
                    return vec![blank(hint, form, wide, p).into_any_element()];
                }
                // A clip without its still.
                return vec![play(view, piece, true, me).into_any_element()];
            };
            let mut all = vec![picture(file, wide).absolute().top_0().left_0().into_any_element()];
            if piece.kind == Kind::Video { all.push(play(view, piece, true, me).into_any_element()); }
            all
        }
    }
}
/// The button that plays a video where it is. While it plays it is not seen, and still stops it.
fn play(view: View, piece: &Piece, seen: bool, me: &WeakEntity<Room>) -> Div {
    let (z, id, me) = (view.z, piece.id.clone(), me.clone());
    div().absolute().inset_0().flex().items_center().justify_center()
        .child(div().id(SharedString::from(format!("canvas-play-{id}"))).size(px(54.0 * z)).rounded_full().flex().items_center().justify_center().cursor_pointer().occlude()
            .when(seen, |d| d.bg(black().opacity(0.5)).child(glyph("play.fill", 21.0 * z, white())))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, _, cx| { let _ = me.update(cx, |room, cx| super::editor::roll(room, &id, cx)); }))
}

/// The name above a piece, the same size however far it is seen from.
/// The head of the design that is chosen: a band as wide as it, with what it is, its name, the screen it is made for and how to open it.
fn head(room: &Room, piece: &Piece, at: Area, light: f32, p: Paint, still: bool, cx: &mut Context<Room>) -> Div {
    let (x, y, w, _) = at;
    let mut row = div().absolute().left(px(x)).top(px(y - 32.0)).w(px(w)).h(px(28.0)).pl(px(4.0)).pr(px(4.0)).flex().items_center().gap(px(7.0)).overflow_hidden().rounded(crate::look::corner::ROW).bg(p.accent.opacity(0.17)).text_size(px(12.0)).whitespace_nowrap()
        .child(div().size(px(20.0)).flex_none().flex().items_center().justify_center().rounded(px(5.0)).bg(p.accent).child(glyph("app-window", 13.0, white())))
        .child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).text_color(p.accent).child(piece.name.clone()));
    if light > 0.01 && w > 190.0 { row = row.child(glow::matrix(light, still)); }
    row = row.child(div().flex_1());
    let locked = piece.locked || room.parts.canvas.studio.as_ref().is_some_and(|s| s.busy(&piece.id));
    if w > 230.0 && !locked && piece.part.is_none() && !piece.empty() {
        let (me, of) = (cx.entity().downgrade(), piece.clone());
        row = row.child(div().occlude().child(super::view::menu_button(SharedString::from(format!("canvas-size-{}", piece.id)), t!("Pantalla"), crate::speech::Edge::Center, true, cx, move |_, _| super::machines::sizes(&me, &of),
            div().h(px(22.0)).px(px(7.0)).flex().items_center().gap(px(4.0)).text_size(px(11.5)).text_color(p.ink).child(super::machines::called(piece)).child(glyph("chevron.down", 9.0, p.ink).bold(true)))));
    }
    if w > 110.0 && !piece.empty() {
        let id = piece.id.clone();
        row = row.child(div().occlude().child(super::view::hover(SharedString::from(format!("canvas-enter-{}", piece.id)), t!("Abrir"), "", crate::speech::Edge::Center, cx, move |s| div().size(px(22.0 * s)).flex().items_center().justify_center().child(glyph("external-link", 13.0 * s, p.ink)))
            .click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.enter(&id); } cx.notify(); })).done()));
    }
    row
}

fn title(room: &Room, piece: &Piece, at: Area, selected: bool, light: f32, p: Paint, still: bool, cx: &mut Context<Room>) -> Div {
    let z = room.parts.canvas.ui.camera.goal().z;
    let (x, y, w, _) = at;
    let ink = if selected { p.ink } else { p.soft };
    let mut row = div().absolute().left(px(x)).top(px(y - 22.0)).h(px(22.0)).max_w(px((w + 82.0 * z).max(48.0))).pb(px(3.0)).flex().items_center().gap(px(4.0)).whitespace_nowrap()
        .text_size(px(11.0)).text_color(ink);
    if light > 0.01 { row = row.child(glow::matrix(light, still)).child(div().w(px(3.0)).flex_none()); }
    if let Some(client) = piece.client.filter(|_| piece.kind == Kind::Page) { row = row.child(svg().data(crate::speech::brand::drawing(client)).size(px(13.0)).flex_none().text_color(ink)); }
    row = row.child(div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(piece.name.clone()));
    if piece.locked { row = row.child(glyph("lock", 11.0, ink).flex_none()); }
    if !piece.label().is_empty() {
        let id = piece.id.clone();
        row = row.child(div().id(SharedString::from(format!("canvas-version-{}", piece.id))).flex_none().px(px(6.0)).py(px(1.0)).rounded(px(6.0)).bg(p.ink.opacity(0.09)).text_color(p.ink)
            .text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).cursor_pointer().occlude().hover(move |s| s.bg(p.ink.opacity(0.18))).child(piece.label())
            .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| {
                let entries = menus::versions(room, &id, cx);
                crate::typing::menu::open(entries, Bounds::new(e.position(), size(px(1.0), px(1.0))), true, window, cx);
            })));
    }
    if let Some(model) = piece.model.as_ref().filter(|_| piece.kind == Kind::Page && piece.client.is_some()) {
        let model = catalog::short(model, piece.client.unwrap_or_default(), room.parts.clients.lists());
        // From afar the name comes first: two halves cut say neither.
        let both = (piece.name.chars().count() + model.chars().count()) as f32 * 7.0 + 44.0 + if piece.label().is_empty() { 0.0 } else { 32.0 };
        if both < w + 82.0 * z { row = row.child(div().min_w_0().truncate().opacity(0.85).child(format!("· {model}"))); }
    }
    let by = match piece.client { Some(client) => Some(bruh_core::board::make::maker(client)), None => piece.model.as_deref().filter(|m| *m == bruh_core::board::make::FLOW).map(|_| bruh_core::board::make::Maker::Flow.name()) };
    if let Some(by) = by.filter(|_| piece.made() && piece.file.is_some() && piece.name.chars().count() as f32 * 7.0 + 90.0 < w + 82.0 * z) { row = row.child(div().flex_none().opacity(0.85).child(format!("· {by}"))); }
    row
}

/// What is at work on a piece, under it.
fn pill(lists: &bruh_core::catalog::Lists, piece: &Piece, work: &super::studio::Work, at: Area, p: Paint, still: bool, cx: &mut Context<Room>) -> Div {
    let (x, y, w, h) = at;
    let bad = hsla(0.0, 0.63, 0.49, 1.0);
    let ink = if work.bad { bad } else { p.ink };
    // Why it did not go is read whole, in as many lines as it takes.
    let mut face = div().map(|d| if work.bad { d.min_h(px(28.0)).max_w(px(380.0)).py(px(6.0)).line_height(px(16.0)) } else { d.h(px(28.0)).whitespace_nowrap() }).pl(px(10.0)).pr(px(5.0)).flex().items_center().gap(px(6.0)).rounded(px(14.0)).bg(p.card).text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(ink).occlude()
        .shadow(vec![BoxShadow { color: p.line, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(1.0), inset: false },
            BoxShadow { color: black().opacity(0.12), offset: point(px(0.0), px(4.0)), blur_radius: px(14.0), spread_radius: px(0.0), inset: false }]);
    if let Some(engine) = &work.engine {
        let logo = svg().data(crate::speech::brand::drawing(engine.client)).size(px(14.0)).flex_none().text_color(ink);
        face = if work.bad || still { face.child(logo) } else { face.child(logo.opacity(0.8 + 0.2 * (beat::turn(2.4) * std::f32::consts::TAU).cos())) };
        face = face.child(if work.makes { bruh_core::board::make::maker(engine.client).to_owned() } else { super::making::name(engine, lists) });
    }
    if work.engine.is_none() && work.makes { face = face.child(bruh_core::board::make::Maker::Flow.name()); }
    let id = piece.id.clone();
    face = face.child(div().map(|d| if work.bad { d.min_w_0().flex_1() } else { d.max_w(px(260.0)).truncate() }).text_color(if work.bad { bad } else { p.soft }).child(work.status.clone()))
        .child(crate::feel::stir(SharedString::from(format!("canvas-stop-{}", piece.id)), div().id(SharedString::from(format!("canvas-stop-{}", piece.id))).size(px(20.0)).flex().items_center().justify_center().rounded(crate::look::corner::SMALL).cursor_pointer().hover(move |s| s.bg(p.line))
            .child(glyph("xmark", 12.0, ink).bold(true))
            .says(if work.bad { t!("Quitar el aviso") } else { t!("Detener") }, "")
            .on_click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.stop(&id); } cx.notify(); }))));
    div().absolute().left(px(x + w / 2.0 - 200.0)).w(px(400.0)).top(px(y + h + 9.0)).flex().justify_center().child(face)
}

/// The box around an element of a design, with its name.
fn element(at: Area, label: Option<String>, p: Paint, faded: bool) -> Vec<AnyElement> {
    let (x, y, w, h) = at;
    let ink = p.accent.opacity(if faded { 0.65 } else { 1.0 });
    let mut all = vec![div().absolute().left(px(x - 1.4)).top(px(y - 1.4)).w(px(w + 2.8)).h(px(h + 2.8)).rounded(px(2.0)).border(px(1.4)).border_color(ink).into_any_element()];
    if let Some(label) = label {
        all.push(div().absolute().left(px(x - 1.4)).top(px(y - 1.4 - 15.0)).h(px(15.0)).max_w(px(240.0)).truncate().px(px(6.0)).rounded_tl(px(4.0)).rounded_tr(px(4.0)).bg(ink)
            .text_size(px(10.5)).line_height(px(15.0)).font_weight(FontWeight::SEMIBOLD).text_color(white()).child(label).into_any_element());
    }
    all
}

pub fn draw(room: &mut Room, size: (f32, f32), window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let p = paint(cx);
    let still = cx.reduce_motion();
    room.parts.canvas.ui.calm = still;
    let view = room.parts.canvas.ui.camera.view();
    if room.parts.canvas.ui.camera.moving() { window.request_animation_frame(); }
    let me = cx.entity().downgrade();
    let focus = room.parts.canvas.ui.focus.clone();
    let mut all = div().id("canvas-surface").absolute().inset_0().overflow_hidden().text_color(p.ink).child(dots(view, p.dot, me.clone()));
    all = gesture::attach(room, all, cx);
    if let Some(focus) = &focus { all = all.track_focus(focus); }
    let Some(s) = room.parts.canvas.studio.as_ref() else { return all.into_any_element() };
    if !s.ready { return all.into_any_element(); }
    // All that moves while something is being made goes by one clock: it may take minutes, and each drawing is of the whole window.
    if !still && s.board.pieces.iter().any(|x| s.lit(&x.id) > 0.0) { beat::again("canvas-busy".into(), 24.0, window, cx); }
    all = all.child(lines(room, view, p));
    let hover = room.parts.canvas.ui.hover.clone();
    let pieces: Vec<Cow<Piece>> = s.board.pieces.iter().filter(|x| !x.hidden).map(|x| place(room, x)).collect();
    // From far away the name of a piece would cover the one right above it.
    let far = view.z < 0.26;
    let under = |a: &Piece| pieces.iter().any(|b| b.id != a.id && (0.0..140.0).contains(&(a.y - (b.y + b.h))) && b.x < a.x + a.w && b.x + b.w > a.x);
    for piece in &pieces {
        let at = rect(view, piece);
        let (x, y, w, h) = at;
        // Out of sight it costs nothing.
        if x > size.0 + 40.0 || y > size.1 + 40.0 || x + w < -80.0 || y + h < -60.0 { continue; }
        let s = room.parts.canvas.studio.as_ref().unwrap();
        let picked = s.pick.as_ref().is_some_and(|k| k.piece == piece.id);
        let selected = picked || s.many.contains(&piece.id);
        let hot = hover.as_deref() == Some(piece.id.as_str());
        let radius = 2.0;
        // No card around it: a picture or a clip is its own edge. A design, a note and an empty place have none of their own.
        let bare = piece.kind != Kind::Page && piece.kind != Kind::Text && piece.file.is_some();
        let body = div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).overflow_hidden().rounded(px(radius))
            .when(!bare, |d| d.bg(p.card).shadow(vec![BoxShadow { color: p.line, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(1.0), inset: false }]))
            .children(inside(room, piece, &s.board, (w, h), view, p, &me));
        let live = s.live.as_deref() == Some(piece.id.as_str());
        // A new one comes in from a little below.
        let body = if still { body.into_any_element() } else {
            body.with_animation(SharedString::from(format!("canvas-in-{}", piece.id)), Animation::new(Duration::from_millis(200)).with_easing(crate::feel::curve(0.2, 0.8, 0.2, 1.0)), move |d, t| d.opacity(t).top(px(y + (1.0 - t) * 10.0))).into_any_element()
        };
        let light = s.lit(&piece.id);
        all = all.child(body);
        if light > 0.01 { all = all.child(glow::aura(at, light, still)); }
        let busy = s.busy(&piece.id);
        if busy { all = all.child(glow::working(at, radius, still)); }
        // Where a connection being pulled would arrive.
        let aimed = matches!(&room.parts.canvas.ui.drag, Some(Drag::Link { from, at, moved: true }) if *from != piece.id && gesture::hit(room, *at).as_deref() == Some(piece.id.as_str()));
        let width = if aimed || live { 2.0 } else if selected || hot { 1.0 } else { 0.0 };
        if width > 0.0 {
            all = all.child(div().absolute().left(px(x - width)).top(px(y - width)).w(px(w + width * 2.0)).h(px(h + width * 2.0)).rounded(px(radius + width)).border(px(width)).border_color(p.ink.opacity(if aimed || live || picked { 1.0 } else if selected { 0.6 } else { 0.35 })));
        }
        let band = selected && s.chosen().len() == 1 && piece.kind == Kind::Page && w > 64.0;
        if band { all = all.child(head(room, piece, at, light, p, still, cx)); }
        else if light > 0.01 || !(far && !selected && !hot && under(piece)) { all = all.child(title(room, piece, at, selected, light, p, still, cx)); }
        let s = room.parts.canvas.studio.as_ref().unwrap();
        if let Some(work) = s.works.get(&piece.id) { all = all.child(pill(room.parts.clients.lists(), piece, work, at, p, still, cx)); }
        // The handle that pulls a connection out of it.
        if (hot || picked) && piece.kind != Kind::Film && !live && !room.parts.canvas.ui.drag.as_ref().is_some_and(Drag::arranging) {
            all = all.child(div().absolute().left(px(x + w + 6.0)).top(px(y + h / 2.0 - 13.0)).size(px(26.0)).flex().items_center().justify_center().cursor_crosshair()
                .child(crate::speech::tip(SharedString::from(format!("canvas-pull-{}", piece.id)), t!("Arrastra para conectar")).child(div().size(px(18.0)).rounded_full().bg(p.card).border(px(1.5)).border_color(p.ink).flex().items_center().justify_center().child(glyph("plus", 12.0, p.ink).bold(true)))));
        }
    }
    // The element under the pointer, and the chosen one.
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let ui = &room.parts.canvas.ui;
    if let Some(pick) = &s.pick {
        if let Some(piece) = pieces.iter().find(|x| x.id == pick.piece).filter(|_| s.live.is_none()) {
            let on = |e: &super::shot::Element| { let (x, y) = view.screen(piece.x + e.x, piece.y + e.y); (x, y, e.w as f32 * view.z, e.h as f32 * view.z) };
            if let Some(e) = ui.aimed.filter(|n| Some(*n) != pick.n).and_then(|n| ui.shots.element(&piece.id, n)) { all = all.children(element(on(e), Some(e.label()), p, true)); }
            if let Some(e) = pick.n.and_then(|n| ui.shots.element(&piece.id, n)) { all = all.children(element(on(e), Some(e.label()), p, false)); }
        }
    }
    // The place being drawn, and the one that waits to be told what it is.
    let frame = match &ui.drag { Some(Drag::Draw { from, to, moved: true, .. }) => Some(bruh_core::board::arrange::between(*from, *to)), _ => None };
    if let Some((x, y, w, h)) = frame {
        let (sx, sy) = view.screen(x, y);
        all = all.child(div().absolute().left(px(sx)).top(px(sy)).w(px(w as f32 * view.z)).h(px(h as f32 * view.z)).rounded(px(2.0)).border_1().border_color(p.ink).bg(p.ink.opacity(0.05)));
    }
    all = all.children(handles::draw(room, p));
    // The button that takes a connection away, at its middle, when the pointer is on it.
    if let Some((from, to)) = ui.wire.clone() {
        let by = |id: &str| pieces.iter().find(|x| x.id == id);
        if let (Some(a), Some(b), None) = (by(&from), by(&to), &ui.drag) {
            let m = along(&wire(view, &pieces, a, b), 0.5);
            let soft = Look::of(cx);
            all = all.child(crate::feel::stir("canvas-cut", div().id("canvas-cut").group("cut").absolute().left(px(m.0 - 11.0)).top(px(m.1 - 11.0)).size(px(22.0)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(p.card).cursor_pointer().occlude()
                .shadow(vec![BoxShadow { color: p.line, offset: point(px(0.0), px(0.0)), blur_radius: px(0.0), spread_radius: px(1.0), inset: false }, BoxShadow { color: black().opacity(0.2), offset: point(px(0.0), px(2.0)), blur_radius: px(8.0), spread_radius: px(0.0), inset: false }])
                .hover(|s| s.bg(rgb(0xdd3333)).text_color(white())).text_color(soft.ink)
                .child(icon("xmark").size(px(12.0)).bold(true))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |room, _, _, cx| {
                    if let Some(s) = &mut room.parts.canvas.studio { s.edit(t!("Desconectar"), |b| b.links.retain(|w| !(w.from == from && w.to == to))); }
                    room.parts.canvas.ui.wire = None;
                    cx.notify();
                }))));
        }
    }
    let _ = me;
    all = all.children(glow::births(room, view, size, still, window));
    all.children(team::draw(room, view, size, window, cx)).into_any_element()
}
