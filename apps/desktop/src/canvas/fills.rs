//! What an element is filled with and the shadow it casts, in the inspector: a colour, a gradient stop by stop, one of the materials
//! drawn here or a picture. All of it ends as the element's own style.
use super::{hand::{self, ANGLE, AT, FILL, GRAIN, SHADE, SHADOW, SIZE, cell, ink_row, pair, tidy}, inspector::{choice, fold, line}, view::hover, *};
use crate::{look::*, room::Room, speech::Edge, typing::menu::Entry};
use bruh_core::board::{Piece, art::{self, Art}, fill::{self, Fill, Gradient, Shadow, Shape}, layers, store};
use serde_json::{Map, Value};
use std::sync::Arc;

/// The colour that is being changed, the material behind an address, and the small pictures of all of them in the colours of the design.
#[derive(Default)]
pub struct Held { pub stop: usize, art: Option<(String, Option<Art>)>, thumbs: Option<(Vec<String>, Vec<(&'static str, Arc<Image>)>)> }

fn hex(c: Hsla) -> String {
    let c = Rgba::from(c);
    let n = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    if c.a > 0.995 { format!("#{:02x}{:02x}{:02x}", n(c.r), n(c.g), n(c.b)) } else { format!("#{:02x}{:02x}{:02x}{:02x}", n(c.r), n(c.g), n(c.b), n(c.a)) }
}
/// A colour out of its variables: a drawing knows nothing of the page it is in.
fn solid(text: &str, html: &str) -> String { hand::colour(text, &layers::variables(html)).map_or_else(|| text.into(), hex) }
/// The colours of a design, the liveliest first, to begin a gradient or a material with.
fn palette(html: &str) -> Vec<String> {
    let all = layers::variables(html);
    let mut found: Vec<Hsla> = vec![];
    for c in all.iter().filter_map(|v| hand::colour(&v.1, &all)).filter(|c| c.a > 0.9) { if !found.iter().any(|f| hex(*f) == hex(c)) { found.push(c); } }
    // A grey, or something almost white or black, is not what a material is made with.
    let lively = |c: &Hsla| c.s * (1.0 - (c.l * 2.0 - 1.0).abs());
    found.sort_by(|a, b| lively(b).total_cmp(&lively(a)));
    let mut out: Vec<String> = found.into_iter().filter(|c| lively(c) > 0.08).take(5).map(hex).collect();
    for c in ["#ff9238", "#ff5a86", "#ffd9a8", "#6fbdf2"] { if out.len() < 4 { out.push(c.into()); } }
    out
}

/// A style of the element: its own in the source, or how it was measured.
fn told(room: &Room, piece: &Piece, n: usize, layer: &str, name: &str) -> String {
    layers::styles(&piece.html, layer).into_iter().rev().find(|(k, _)| k == name).map(|(_, v)| v).unwrap_or_else(|| room.parts.canvas.ui.shots.element(&piece.id, n).map(|e| e.look(name).to_owned()).unwrap_or_default())
}
fn art_of(room: &Room, address: &str) -> Option<Art> {
    room.parts.canvas.ui.hand.as_ref()?.fill.art.as_ref().filter(|a| a.0 == address).and_then(|a| a.1.clone())
}
/// Reads the material the element has, once for each address.
pub fn sync(room: &mut Room, piece: &Piece, n: usize, layer: &str) {
    let Fill::Image(address) = fill::read(&told(room, piece, n, layer, "background-image")) else { return };
    let Some(home) = room.parts.canvas.studio.as_ref().map(|s| s.home.clone()) else { return };
    let Some(hand) = &mut room.parts.canvas.ui.hand else { return };
    if hand.fill.art.as_ref().is_some_and(|a| a.0 == address) { return; }
    let made = store::find(&home, &address).filter(|f| f.extension().is_some_and(|e| e == "svg")).and_then(|f| std::fs::read_to_string(f).ok()).and_then(|svg| art::made(&svg));
    hand.fill.art = Some((address, made));
}
/// What the fields of the fill and of the shadow say.
pub fn values(room: &Room, piece: &Piece, n: usize, layer: &str, all: &mut [String]) {
    let stop = room.parts.canvas.ui.hand.as_ref().map_or(0, |h| h.fill.stop);
    match fill::read(&told(room, piece, n, layer, "background-image")) {
        Fill::Gradient(g) => { let s = &g.stops[stop.min(g.stops.len() - 1)]; (all[FILL], all[AT], all[ANGLE]) = (s.colour.clone(), tidy(s.at), tidy(g.angle)); }
        Fill::Image(address) => if let Some(a) = art_of(room, &address) {
            all[FILL] = a.colours.get(stop.min(a.colours.len().max(1) - 1)).cloned().unwrap_or_default();
            all[SIZE] = if a.size > 0.0 { tidy(a.size) } else { String::new() };
            all[GRAIN] = tidy(a.grain * 100.0);
        },
        _ => {}
    }
    if let Some(s) = fill::shadows(&told(room, piece, n, layer, "box-shadow")).and_then(|s| s.into_iter().next()) {
        (all[SHADOW], all[SHADOW + 1], all[SHADOW + 2], all[SHADE]) = (tidy(s.x), tidy(s.y), tidy(s.blur), s.colour);
    }
}
fn laid(room: &Room, art: &Art) -> Vec<(&'static str, String)> {
    let Some((s, svg)) = room.parts.canvas.studio.as_ref().zip(art.svg()) else { return vec![] };
    store::draw(&s.home, &s.board.id, &svg).map(|file| art.styles(&store::address(&file, &s.board.id))).unwrap_or_default()
}
/// The styles that come of what was typed in those fields.
pub fn written(room: &Room, id: &str, n: usize, all: &[(usize, String)]) -> Map<String, Value> {
    let mut out = Map::new();
    let Some(piece) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)) else { return out };
    let Some(layer) = layers::layer_at(&piece.html, n) else { return out };
    let stop = room.parts.canvas.ui.hand.as_ref().map_or(0, |h| h.fill.stop);
    let number = |v: &str| v.trim_end_matches(['%', '°', ' ']).trim_end_matches("px").parse::<f64>().ok().filter(|v| v.is_finite());
    if all.iter().any(|(i, _)| !(SHADOW..=SHADE).contains(i)) {
        match fill::read(&told(room, piece, n, &layer, "background-image")) {
            Fill::Gradient(mut g) => {
                let at = stop.min(g.stops.len() - 1);
                for (i, said) in all { match (*i, number(said)) { (FILL, _) if !said.is_empty() => g.stops[at].colour = said.clone(), (AT, Some(v)) => g.stops[at].at = v.clamp(0.0, 100.0), (ANGLE, Some(v)) => g.angle = v.rem_euclid(360.0), _ => {} } }
                out.insert("background-image".into(), g.css().into());
            }
            Fill::Image(address) => if let Some(mut a) = art_of(room, &address) {
                let at = stop.min(a.colours.len().max(1) - 1);
                for (i, said) in all { match (*i, number(said)) {
                    (FILL, _) => if let (Some(c), Some(own)) = (art::colour(&solid(said, &piece.html)), a.colours.get_mut(at)) { *own = c },
                    (SIZE, v) => a.size = v.unwrap_or(0.0).max(0.0), (GRAIN, Some(v)) => a.grain = (v / 100.0).clamp(0.0, 1.0), _ => {}
                } }
                for (k, v) in laid(room, &a) { out.insert(k.into(), v.into()); }
            },
            _ => {}
        }
    }
    if all.iter().any(|(i, _)| (SHADOW..=SHADE).contains(i)) {
        if let Some(mut s) = fill::shadows(&told(room, piece, n, &layer, "box-shadow")) {
            if s.is_empty() { s.push(Shadow { x: 0.0, y: 8.0, blur: 24.0, spread: 0.0, colour: "#0000002e".into(), inset: false }); }
            for (i, said) in all { match (*i - SHADOW.min(*i), number(said)) { (0, Some(v)) => s[0].x = v, (1, Some(v)) => s[0].y = v, (2, Some(v)) => s[0].blur = v.max(0.0), (3, _) if *i == SHADE && !said.is_empty() => s[0].colour = said.clone(), _ => {} } }
            out.insert("box-shadow".into(), fill::cast(&s).into());
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Way { Colour, Gradient, Art, Image }
/// Fills it in another way, with the colours the design already has.
pub fn turn(room: &mut Room, to: Way, cx: &mut Context<Room>) {
    hand::commit(room, cx);
    let Some((piece, n, layer)) = hand::picked(room) else { return };
    if let Some(h) = &mut room.parts.canvas.ui.hand { h.fill.stop = 0; }
    match to {
        Way::Colour => hand::put(room, &[("background-image", "none".into())], cx),
        Way::Gradient => {
            let all = palette(&piece.html);
            let now = told(room, &piece, n, &layer, "background-color");
            let from = if hand::colour(&now, &layers::variables(&piece.html)).is_some_and(|c| c.a > 0.5) { now } else { all[0].clone() };
            let next = all.iter().find(|c| **c != solid(&from, &piece.html)).cloned().unwrap_or_else(|| "#ff9238".into());
            hand::put(room, &[("background-image", Gradient::between(&from, &next).css()), ("background-size", "auto".into()), ("background-repeat", "no-repeat".into())], cx);
        }
        Way::Art => material(room, "mesh", cx),
        Way::Image => {
            let paths = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t!("Usar de fondo").into()) });
            let of = (piece.id.clone(), n);
            cx.spawn(async move |this, cx| if let Ok(Ok(Some(paths))) = paths.await { let _ = this.update(cx, |room, cx| {
                // Another one may have been picked while the window of files was open.
                if hand::picked(room).is_none_or(|p| (p.0.id, p.1) != of) { return; }
                let Some(s) = &room.parts.canvas.studio else { return };
                let Some(address) = paths.first().and_then(|p| store::keep(&s.home, &s.board.id, p).ok()).map(|f| store::address(&f, &s.board.id)) else { return };
                hand::put(room, &[("background-image", format!("url(\"{address}\")")), ("background-size", "cover".into()), ("background-repeat", "no-repeat".into()), ("background-position", "center".into())], cx);
            }); }).detach();
        }
    }
}
fn begun(kind: &str, colours: &[String]) -> Art {
    let many = matches!(kind, "mesh" | "aurora" | "blob" | "dunes");
    let two = matches!(kind, "triangles" | "rays" | "constellation");
    Art { kind: kind.into(), colours: colours.iter().take(if many { 5 } else if two { 2 } else { 1 }).cloned().collect(), grain: if matches!(kind, "mesh" | "aurora" | "dunes") { 0.35 } else if kind == "grain" { 0.5 } else { 0.0 }, ..Art::default() }
}
/// One of the materials, with the colours of the one there is or of the design.
pub fn material(room: &mut Room, kind: &str, cx: &mut Context<Room>) {
    hand::commit(room, cx);
    let Some((piece, _, _)) = hand::picked(room) else { return };
    let art = begun(kind, &palette(&piece.html));
    let styles = laid(room, &art);
    hand::put(room, &styles, cx);
}
fn change(room: &mut Room, cx: &mut Context<Room>, run: impl FnOnce(&mut Fill, &mut Option<Art>, &mut usize)) {
    hand::commit(room, cx);
    let Some((piece, n, layer)) = hand::picked(room) else { return };
    let mut fill = fill::read(&told(room, &piece, n, &layer, "background-image"));
    let mut art = match &fill { Fill::Image(a) => art_of(room, a), _ => None };
    let mut stop = room.parts.canvas.ui.hand.as_ref().map_or(0, |h| h.fill.stop);
    run(&mut fill, &mut art, &mut stop);
    if let Some(h) = &mut room.parts.canvas.ui.hand { h.fill.stop = stop; }
    let styles = match (fill, art) { (Fill::Gradient(g), _) => vec![("background-image", g.css())], (_, Some(a)) => laid(room, &a), _ => return };
    hand::put(room, &styles, cx);
}
fn called(kind: &str) -> &'static str {
    match kind { "mesh" => t!("Malla de color"), "aurora" => t!("Aurora"), "topography" => t!("Curvas de nivel"), "halftone" => t!("Semitono"), "rays" => t!("Rayos"), "rings" => t!("Anillos"), "blob" => t!("Mancha"), "dunes" => t!("Dunas"), "constellation" => t!("Constelación"),
        "dots" => t!("Puntos"), "grid" => t!("Cuadrícula"), "lines" => t!("Líneas"), "crosses" => t!("Cruces"), "waves" => t!("Ondas"), "checks" => t!("Ajedrez"), "hexagons" => t!("Hexágonos"), "triangles" => t!("Triángulos"), "scales" => t!("Escamas"), _ => t!("Grano") }
}

/// A line of small buttons over something, as «one more» or «turn it round».
fn act(id: &'static str, icon: &'static str, name: &'static str, cx: &mut Context<Room>, run: fn(&mut Room, &mut Context<Room>)) -> AnyElement {
    let ink = Look::of(cx).ink;
    hover(id, name, "", Edge::Trailing, cx, move |s| div().size(px(24.0)).flex().items_center().justify_center().child(glyph(icon, 13.0 * s, ink))).click(cx.listener(move |room, _, _, cx| run(room, cx))).done().into_any_element()
}
/// The colours of the fill, to choose which one is being changed.
fn chosen(room: &Room, piece: &Piece, all: &[String], stop: usize, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let vars = layers::variables(&piece.html);
    let _ = room;
    all.iter().enumerate().fold(div().flex().items_center().gap(px(3.0)), |row, (i, c)| row.child(div().id(("fill-stop", i)).p(px(2.0)).rounded(px(8.0)).border_1().border_color(if i == stop { l.ink.opacity(0.75) } else { transparent_black() }).cursor_pointer()
        .child(hand::swatch(hand::colour(c, &vars), 18.0, &l))
        .on_click(cx.listener(move |room, _, _, cx| { hand::commit(room, cx); if let Some(h) = &mut room.parts.canvas.ui.hand { h.fill.stop = i; } cx.notify(); }))))
}

/// What the element is filled with.
pub fn ground(room: &mut Room, piece: &Piece, mut body: Stateful<Div>, off: bool, cx: &mut Context<Room>) -> Stateful<Div> {
    let (head, open) = fold(room, "fill", t!("Fondo"), cx);
    body = body.child(head);
    let Some((_, n, layer)) = hand::picked(room).filter(|_| open) else { return body };
    let l = Look::of(cx);
    let css = told(room, piece, n, &layer, "background-image");
    let now = fill::read(&css);
    let art = match &now { Fill::Image(a) => art_of(room, a), _ => None };
    let way = match (&now, &art) { (Fill::Plain, _) => Some(Way::Colour), (Fill::Gradient(_), _) => Some(Way::Gradient), (_, Some(_)) => Some(Way::Art), (Fill::Image(_), _) => Some(Way::Image), _ => None };
    let mut tabs = div().h(px(28.0)).flex_none().p(px(2.0)).flex().gap(px(1.0)).rounded(corner::SMALL).bg(l.ink.opacity(0.055)).when(off, |d| d.opacity(0.5));
    for (i, (to, name)) in [(Way::Colour, t!("Color")), (Way::Gradient, t!("Degradado")), (Way::Art, t!("Material")), (Way::Image, t!("Imagen"))].into_iter().enumerate() {
        let on = way == Some(to);
        tabs = tabs.child(div().id(("fill-way", i)).flex_grow(1.0).h_full().px(px(4.0)).flex().items_center().justify_center().rounded(px(6.0)).text_size(px(11.0)).map(|d| if on { d.bg(l.paper).shadow_sm().font_weight(FontWeight::SEMIBOLD) } else { d.text_color(l.soft).hover(|s| s.text_color(l.ink)) }).child(name)
            .when(!off, |d| d.cursor_pointer().on_click(cx.listener(move |room, _, _, cx| if !on || to == Way::Image { turn(room, to, cx) }))));
    }
    body = body.child(tabs);
    let f = room.parts.canvas.ui.hand.as_ref().unwrap().fields.clone();
    let stop = room.parts.canvas.ui.hand.as_ref().map_or(0, |h| h.fill.stop);
    match (now, art) {
        (Fill::Gradient(g), _) => {
            let vars = layers::variables(&piece.html);
            let dye = |c: &str| hand::colour(c, &vars).unwrap_or(l.ink.opacity(0.2));
            // The whole of it from side to side, whatever its angle: between two stops, a gradient of its own.
            let mut bar = div().relative().h(px(26.0)).mt(px(8.0)).flex_none().rounded(corner::SMALL).overflow_hidden().border_1().border_color(l.ink.opacity(0.12)).bg(dye(&g.stops[g.stops.len() - 1].colour));
            let mut from = (0.0, dye(&g.stops[0].colour));
            for s in &g.stops {
                let to = ((s.at / 100.0).clamp(0.0, 1.0) as f32, dye(&s.colour));
                if to.0 > from.0 { bar = bar.child(div().absolute().top_0().bottom_0().left(relative(from.0)).w(relative(to.0 - from.0)).bg(linear_gradient(90.0, linear_color_stop(from.1, 0.0), linear_color_stop(to.1, 1.0)))); }
                from = to;
            }
            let shape = g.shape;
            let me = cx.entity().downgrade();
            let shapes = move |_: &mut Window, _: &mut App| [(Shape::Linear, t!("Lineal")), (Shape::Radial, t!("Radial")), (Shape::Conic, t!("Cónico"))].into_iter().map(|(to, name)| { let me = me.clone(); Entry::row(name, move |_, cx| { let _ = me.update(cx, |room, cx| change(room, cx, |f, _, _| if let Fill::Gradient(g) = f { *g = g.shaped(to) })); }).on(shape == to) }).collect();
            let at = stop.min(g.stops.len() - 1);
            let colours: Vec<String> = g.stops.iter().map(|s| s.colour.clone()).collect();
            body = body.child(bar)
                .child(div().pt(px(6.0)).flex().items_center().child(div().flex_1().min_w_0().overflow_hidden().child(chosen(room, piece, &colours, at, cx)))
                    .when(g.stops.len() < 8, |d| d.child(act("fill-more", "plus", t!("Añadir un color"), cx, |room, cx| change(room, cx, |f, _, stop| if let Fill::Gradient(g) = f { *stop = g.more() }))))
                    .when(g.stops.len() > 2, |d| d.child(act("fill-less", "minus", t!("Quitar este color"), cx, |room, cx| change(room, cx, |f, _, stop| if let Fill::Gradient(g) = f { g.stops.remove((*stop).min(g.stops.len() - 1)); *stop = 0; }))))
                    .child(act("fill-turn", "arrow-left-right", t!("Dar la vuelta"), cx, |room, cx| change(room, cx, |f, _, _| if let Fill::Gradient(g) = f { g.turned() }))))
                .child(ink_row(room, piece, FILL, t!("Color"), off, cx).pt(px(6.0)))
                .child(pair().pt(px(6.0)).child(cell(&f[AT], t!("Sitio %"), off, cx)).when(shape != Shape::Radial, |d| d.child(cell(&f[ANGLE], t!("Ángulo"), off, cx))))
                .child(line(t!("Forma"), choice("fill-shape", t!("Forma"), match shape { Shape::Linear => t!("Lineal"), Shape::Radial => t!("Radial"), Shape::Conic => t!("Cónico") }.into(), cx, shapes), &l));
        }
        (_, Some(a)) => {
            let at = stop.min(a.colours.len().max(1) - 1);
            body = body.child(shelf(room, piece, &a.kind, cx));
            if !a.colours.is_empty() && a.kind != "grain" {
                body = body.child(div().pt(px(8.0)).flex().items_center().child(div().flex_1().min_w_0().overflow_hidden().child(chosen(room, piece, &a.colours, at, cx)))
                        .when(a.colours.len() < 6, |d| d.child(act("fill-more", "plus", t!("Añadir un color"), cx, |room, cx| change(room, cx, |_, a, stop| if let Some(a) = a { let next = a.colours[(*stop).min(a.colours.len() - 1)].clone(); a.colours.push(next); *stop = a.colours.len() - 1; }))))
                        .when(a.colours.len() > 1, |d| d.child(act("fill-less", "minus", t!("Quitar este color"), cx, |room, cx| change(room, cx, |_, a, stop| if let Some(a) = a { a.colours.remove((*stop).min(a.colours.len() - 1)); *stop = 0; })))))
                    .child(ink_row(room, piece, FILL, t!("Color"), off, cx).pt(px(6.0)));
            }
            let sized = !matches!(a.kind.as_str(), "mesh" | "aurora" | "blob" | "dunes");
            body = body.child(pair().pt(px(6.0)).when(sized, |d| d.child(cell(&f[SIZE], t!("Tamaño"), off, cx))).when(!a.repeats() || a.kind == "grain", |d| d.child(cell(&f[GRAIN], t!("Grano"), off, cx))));
            // Only what is thrown with dice has another throw.
            if matches!(a.kind.as_str(), "mesh" | "aurora" | "topography" | "halftone" | "blob" | "dunes" | "constellation") {
                body = body.child(div().pt(px(8.0)).child(button("fill-again", t!("Otra versión"), false, cx).on_click(cx.listener(|room, _, _, cx| change(room, cx, |_, a, _| if let Some(a) = a { a.seed = a.seed % 9999 + 1 })))));
            }
        }
        (Fill::Other, _) => body = body.child(div().pt(px(8.0)).text_size(text::NOTE).text_color(l.soft).child(t!("Varias capas, una sobre otra: cámbialas desde el chat."))),
        _ => {}
    }
    // What is behind a pattern or a cut-out is seen through it.
    body.child(ink_row(room, piece, 1, if way == Some(Way::Colour) { t!("Color") } else { t!("Detrás") }, off, cx).pt(px(6.0)))
}
/// All the materials, each drawn with the colours of the design.
fn shelf(room: &mut Room, piece: &Piece, on: &str, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let colours = palette(&piece.html);
    let hand = room.parts.canvas.ui.hand.as_mut().unwrap();
    if hand.fill.thumbs.as_ref().is_none_or(|t| t.0 != colours) {
        let all = art::FULL.iter().chain(&art::TILES).filter_map(|k| Some((*k, Arc::new(Image::from_bytes(ImageFormat::Svg, begun(k, &colours).thumb(42.0, 32.0)?.into_bytes()))))).collect();
        hand.fill.thumbs = Some((colours, all));
    }
    let thumbs = hand.fill.thumbs.as_ref().unwrap().1.clone();
    thumbs.into_iter().fold(div().pt(px(8.0)).flex().flex_wrap().gap(px(4.0)), |d, (kind, picture)| {
        let mine = kind == on;
        d.child(hover(SharedString::from(format!("art-{kind}")), called(kind), "", Edge::Leading, cx, move |_| div().w(px(43.0)).h(px(33.0)).rounded(px(7.0)).border_1().border_color(if mine { l.ink.opacity(0.8) } else { l.ink.opacity(0.10) }).bg(l.paper).overflow_hidden()
            .child(img(picture).size_full().object_fit(ObjectFit::Cover).rounded(px(6.0)))).click(cx.listener(move |room, _, _, cx| material(room, kind, cx))).done())
    })
}

/// Shadows ready to use, from the closest to the paper to the furthest from it.
pub const SHADOWS: [&str; 5] = ["0px 1px 2px 0px #0000001f", "0px 6px 16px -2px #0000001f, 0px 1px 2px 0px #00000014", "0px 18px 40px -8px #00000038, 0px 2px 4px 0px #00000014", "6px 6px 0px 0px #000000", "inset 0px 1px 3px 0px #00000033"];
fn cast(i: usize) -> &'static str { [t!("Pegada"), t!("Suave"), t!("Elevada"), t!("Dura"), t!("Hacia dentro")][i] }
/// The shadow of the element.
pub fn shade(room: &mut Room, piece: &Piece, body: Stateful<Div>, off: bool, cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    let Some((_, n, layer)) = hand::picked(room) else { return body };
    let css = told(room, piece, n, &layer, "box-shadow");
    let all = fill::shadows(&css);
    let is = all.as_ref().and_then(|a| (0..SHADOWS.len()).find(|i| fill::shadows(SHADOWS[*i]).as_ref() == Some(a)));
    let none = all.as_ref().is_some_and(Vec::is_empty);
    let me = cx.entity().downgrade();
    let list = move |_: &mut Window, _: &mut App| std::iter::once((t!("Ninguna"), none, "none")).chain((0..SHADOWS.len()).map(|i| (cast(i), is == Some(i), SHADOWS[i]))).map(|(name, on, css)| { let me = me.clone(); Entry::row(name, move |_, cx| { let _ = me.update(cx, |room, cx| hand::style(room, "box-shadow", css, cx)); }).on(on) }).collect();
    let words = if none { t!("Ninguna") } else { is.map_or(t!("A medida"), cast) };
    let body = body.child(line(t!("Sombra"), choice("fill-shadow", t!("Sombra"), words.into(), cx, list), &l));
    if none || all.is_none() { return body; }
    let f = room.parts.canvas.ui.hand.as_ref().unwrap().fields.clone();
    body.child(pair().pt(px(6.0)).child(cell(&f[SHADOW], "X", off, cx)).child(cell(&f[SHADOW + 1], "Y", off, cx))).child(pair().pt(px(6.0)).child(cell(&f[SHADOW + 2], t!("Desenfoque"), off, cx)))
        .child(ink_row(room, piece, SHADE, t!("Color"), off, cx).pt(px(6.0)))
}

#[cfg(test)]
mod tests {
    // One by one: gpui brings a `test` of its own.
    use super::{SHADOWS, art, begun, fill, palette, solid};
    #[test]
    fn a_material_begins_with_the_colours_of_the_design() {
        let all = palette("<style>:root{--papel:#fdfaf5;--tinta:#111111;--marca:#c2571f;--otra:var(--marca)}</style>");
        assert_eq!((all[0].as_str(), all.len()), ("#c2571f", 4));
        assert!(!all.contains(&"#111111".to_owned()));
        for k in art::FULL.iter().chain(&art::TILES) { let a = begun(k, &all); assert!(a.svg().is_some() && a.thumb(42.0, 32.0).is_some_and(|t| t.starts_with("<svg") && t.ends_with("</svg>")), "{k}"); }
        assert_eq!(solid("var(--a)", "<style>:root{--a:rgb(255 0 0)}</style>"), "#ff0000");
    }
    #[test]
    fn the_shadows_that_are_offered_are_known_again() { for s in SHADOWS { assert_eq!(fill::cast(&fill::shadows(s).unwrap()), s); } }
}
