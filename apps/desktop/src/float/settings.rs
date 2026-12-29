//! His rows in Ajustes › Aspecto, as AvatarSettings.swift and SettingsKit.swift lay them out: figure, colours, on screen and hiding.
use super::{hub::*, place::*};
use crate::{feel::spring, look::*, speech::tip, typing::menu::{self, Entry}, room::{Room, settings::kit}};
use bruh_figure::{LOOKS, Mood, Palette, Shape};
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use std::sync::{Arc, OnceLock};

pub(super) const NAMES: [&str; 12] = ["Bruh", mark!("Océano"), mark!("Aurora"), mark!("Bosque"), mark!("Mandarina"), mark!("Lima"), mark!("Cielo"), mark!("Uva"), mark!("Chicle"), mark!("Limón"), mark!("Menta"), mark!("Tinta")];
const STYLES: [&str; 2] = [mark!("Colorido"), mark!("Blanco y negro")];
/// `Hideout`, under the names the choice is kept by; the notch is this app's own third place.
const HIDEOUTS: [(&str, &str); 3] = [("tab", mark!("Pestaña lateral")), ("bar", mark!("Barra de menú")), ("notch", mark!("Notch"))];
const HIDEOUT_NAMES: [&str; 3] = [HIDEOUTS[0].1, HIDEOUTS[1].1, HIDEOUTS[2].1];

/// A choice made here: kept, seen at once on the desktop and in the window.
fn choose<E: 'static>(hub: &Entity<Hub>, cx: &mut Context<Room>, make: impl Fn(&mut Hub, &mut Context<Hub>) + 'static) -> impl Fn(&E, &mut Window, &mut App) + 'static {
    let hub = hub.clone();
    cx.listener(move |_, _: &E, _, cx| {
        hub.update(cx, |h, cx| { make(h, cx); h.save(); h.flush(cx); h.tick_soon(cx); cx.notify(); });
        cx.notify();
    })
}
fn toggle(id: &'static str, on: bool, hub: &Entity<Hub>, window: &mut Window, cx: &mut Context<Room>, set: impl Fn(&mut Hub, bool) + 'static) -> AnyElement {
    let hub = hub.clone();
    kit::switch(id, on, window, cx, move |_, on, _, cx| hub.update(cx, |h, cx| { set(h, on); h.save(); h.tick_soon(cx); cx.notify(); }))
}
/// One of a few, each with its picture: SettingChoice.
fn pick(id: (&'static str, usize), name: &'static str, on: bool, face: AnyElement, cx: &App) -> Stateful<Div> {
    let l = Look::of(cx);
    div().id(id).min_w(px(32.0)).h(px(32.0)).px(px(4.0)).flex().items_center().justify_center().rounded(px(8.0)).cursor_pointer().bg(l.ink.opacity(if on { 0.11 } else { 0.0 }))
        .hover(move |d| d.bg(l.ink.opacity(if on { 0.11 } else { 0.07 }))).active(move |d| d.bg(l.ink.opacity(0.12)))
        .aria_label(name).child(face)
}
/// The chosen one with its menu: SettingMenu.
fn menu(id: &'static str, names: &'static [&'static str], at: usize, hub: &Entity<Hub>, cx: &mut Context<Room>, pick: impl Fn(&mut Hub, usize, &mut Context<Hub>) + Clone + 'static) -> AnyElement {
    let picks: Vec<std::rc::Rc<dyn Fn(&(), &mut Window, &mut App)>> = (0..names.len()).map(|i| {
        let pick = pick.clone();
        std::rc::Rc::new(choose(hub, cx, move |h, cx| if i != at { pick(h, i, cx); h.body.chimes.play(Chime::Pick); })) as _
    }).collect();
    let entries = move |_: &mut Window, _: &mut App| names.iter().zip(&picks).enumerate().map(|(i, (name, pick))| { let pick = pick.clone(); Entry::row(bruh_lang::tr(*name), move |w, cx| pick(&(), w, cx)).on(i == at) }).collect();
    menu::trigger(id, true, entries, kit::chosen(id, bruh_lang::tr(names[at]).into(), Look::of(cx))).mr(px(-8.0)).into_any_element()
}
/// The silhouettes, each with its name, and a ring that closes around the chosen one.
fn figures(hub: &Entity<Hub>, chosen: Shape, thumbs: Vec<Arc<RenderImage>>, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let still = cx.reduce_motion();
    // Two rows: Bruh and his team, and the humanoid with his.
    let one = |i: usize, shape: Shape, cx: &mut Context<Room>| {
        let on = chosen == shape;
        let group = SharedString::from(shape.title());
        let ring = div().absolute().inset_0().rounded(px(12.0)).border_color(if on { kit::accent(cx) } else { l.ink.opacity(0.0) }).border_1();
        let ring: AnyElement = if on {
            let ring = ring.border_2();
            if still { ring.into_any_element() } else { ring.with_spring(("ring", i), SpringAnimation::new(spring(0.32, 0.4)).to(1.0).from(0.0), |e, v| { let out = px(-3.0 * (1.0 - v)); e.top(out).bottom(out).left(out).right(out) }).into_any_element() }
        } else { ring.group_hover(group.clone(), move |d| d.border_color(l.ink.opacity(0.25))).into_any_element() };
        let picture = div().w_full().h(px(76.0)).rounded(px(9.0)).overflow_hidden().bg(l.ink.opacity(if on { 0.09 } else { 0.045 })).flex().justify_center().items_end()
            .when_some(thumbs.get(i).cloned(), |d, image| d.child(img(ImageSource::Render(image)).w(px(65.0)).h(px(68.0))));
        press(div().id(("figure", i)).group(group).flex_1().min_w_0().flex().flex_col().items_center().gap(px(4.0))).aria_label(bruh_lang::tr(shape.title()))
            .child(div().relative().w_full().p(px(3.0)).child(picture).child(ring))
            .child(div().text_size(px(11.0)).line_height(px(14.0)).whitespace_nowrap().when(on, |d| d.font_weight(FontWeight::SEMIBOLD)).text_color(if on { l.ink } else { l.soft }).child(bruh_lang::tr(shape.title())))
            .on_click(choose(hub, cx, move |h, _| if h.c.shape != shape { h.c.shape = shape; h.body.chimes.play(Chime::Pick); crate::typing::touch::align(); }))
    };
    const ROW: usize = 6;
    div().p(px(10.0)).flex().flex_col().gap(px(10.0)).children((0..Shape::ALL.len().div_ceil(ROW)).map(|r| div().flex().gap(px(6.0)).children((r * ROW..((r + 1) * ROW).min(Shape::ALL.len())).map(|i| one(i, Shape::ALL[i], cx)).collect::<Vec<_>>())).collect::<Vec<_>>())
}

/// A round sample of a palette, from its top left to its bottom right.
pub(super) fn swatch(i: usize) -> Arc<RenderImage> {
    static ALL: OnceLock<[Arc<RenderImage>; LOOKS.len()]> = OnceLock::new();
    ALL.get_or_init(|| std::array::from_fn(|i| {
        let (pixels, n) = disc(&LOOKS[i], 48);
        Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(n, n, pixels).expect("a square"))]))
    }))[i].clone()
}
/// BGRA, straight alpha.
fn disc(colours: &Palette, n: u32) -> (Vec<u8>, u32) {
    let mut out = vec![0u8; (n * n * 4) as usize];
    let r = n as f32 / 2.0;
    for y in 0..n {
        for x in 0..n {
            let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
            let a = (r - dx.hypot(dy)).clamp(0.0, 1.0);
            if a <= 0.0 { continue; }
            let place = (x + y) as f32 / (2 * (n - 1)) as f32 * (colours.len() - 1) as f32;
            let i = (place as usize).min(colours.len() - 2);
            let t = place - i as f32;
            let c: [f32; 3] = std::array::from_fn(|k| colours[i][k] + (colours[i + 1][k] - colours[i][k]) * t);
            out[((y * n + x) * 4) as usize..][..4].copy_from_slice(&[(c[2] * 255.0) as u8, (c[1] * 255.0) as u8, (c[0] * 255.0) as u8, (a * 255.0) as u8]);
        }
    }
    (out, n)
}

/// The SF Symbols of the edges: a screen with the half he holds on to filled.
pub fn perch_icon(perch: Perch, ink: Hsla) -> AnyElement {
    if perch == Perch::Free { return glyph("move", 18.0, ink).into_any_element(); }
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let at = |x: f32, y: f32, w: f32, h: f32| Bounds::new(b.origin + point(px(x), px(y)), size(px(w), px(h)));
        window.paint_quad(quad(at(0.0, 0.0, 15.0, 12.0), px(3.0), transparent_black(), px(1.3), ink, BorderStyle::Solid));
        let half = match perch { Perch::Left => at(2.4, 2.4, 4.4, 7.2), Perch::Right => at(8.2, 2.4, 4.4, 7.2), Perch::Top => at(2.4, 2.4, 10.2, 3.2), _ => at(2.4, 6.4, 10.2, 3.2) };
        window.paint_quad(fill(half, ink).corner_radii(px(1.0)));
    }).w(px(15.0)).h(px(12.0)).flex_none().into_any_element()
}
/// Him from the front at a size in points: the head with its two ears over the chest.
pub(super) fn person_icon(size_: f32, ink: Hsla) -> AnyElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let s = size_;
        let at = |x: f32, y: f32, w: f32, h: f32| Bounds::new(b.origin + point(px(x), px(y)), size(px(w), px(h)));
        for ear in [[(0.22, 0.02), (0.20, 0.34), (0.50, 0.14)], [(0.78, 0.0), (0.80, 0.34), (0.50, 0.14)]] {
            let mut path = PathBuilder::fill();
            path.move_to(b.origin + point(px(ear[0].0 * s), px(ear[0].1 * s)));
            for p in &ear[1..] { path.line_to(b.origin + point(px(p.0 * s), px(p.1 * s))); }
            path.close();
            if let Ok(path) = path.build() { window.paint_path(path, ink); }
        }
        window.paint_quad(fill(at(s * 0.20, s * 0.11, s * 0.60, s * 0.48), ink).corner_radii(px(s * 0.23)));
        window.paint_quad(fill(at(s * 0.24, s * 0.65, s * 0.52, s * 0.35), ink).corner_radii(Corners { top_left: px(s * 0.17), top_right: px(s * 0.17), bottom_left: px(s * 0.06), bottom_right: px(s * 0.06) }));
    }).size(px(size_)).flex_none().into_any_element()
}
/// The whole page. `found` is the setting the search has just led to.
pub fn rows(hub: &Entity<Hub>, found: Option<&'static str>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    hub.update(cx, |h, cx| h.want_thumbs(cx));
    let l = Look::of(cx);
    let h = hub.read(cx);
    let c = h.c.clone();
    let hideout = HIDEOUTS.iter().position(|o| o.0 == h.body.prefs.text("hideout")).unwrap_or(0);
    let thumbs = h.thumbs.as_ref().map(|t| t.1.clone()).unwrap_or_default();
    let row = |title: &'static str, note: &'static str, control: AnyElement, cx: &App| kit::row(bruh_lang::tr(title), note, None, Some(control), found == Some(title), cx);
    let dim = |d: AnyElement| div().when(c.mono, |d| d.opacity(0.45)).child(d).into_any_element();

    let mono = c.mono;
    let adaptive = toggle("adaptive", c.adaptive, hub, window, cx, move |h, on| if !mono { h.c.adaptive = on });
    let palettes = div().flex().flex_wrap().justify_end().max_w(px(222.0)).gap(px(6.0)).children((0..LOOKS.len()).map(|i| {
        let (on, mono) = (!c.adaptive && c.palette == i, c.mono);
        tip(NAMES[i], bruh_lang::tr(NAMES[i])).child(press(div().id(("palette", i)).size(px(31.0)).flex().items_center().justify_center().rounded_full().border_2().border_color(if on { kit::accent(cx) } else { l.ink.opacity(0.0) }))
            .aria_label(bruh_lang::tr(NAMES[i]))
            .child(img(ImageSource::Render(swatch(i))).size(px(24.0)))
            .on_click(choose(hub, cx, move |h, _| if !mono { h.c.palette = i; h.c.adaptive = false; h.body.chimes.play(Chime::Pick); })))
    }));
    let texture = div().flex().gap(px(4.0)).children([(0u8, t!("Lisa")), (1, t!("Puntos")), (2, "ASCII")].into_iter().map(|(kind, name)| {
        let on = c.texture == kind;
        let ink = if on { l.ink } else { l.soft };
        let face = match kind {
            0 => div().size(px(15.0)).rounded_full().bg(ink).into_any_element(),
            1 => glyph("circle-dot-dashed", 18.0, ink).bold(true).into_any_element(),
            _ => div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).font_family(if cfg!(windows) { "Consolas" } else { "Menlo" }).text_color(ink).child("A%").into_any_element(),
        };
        tip(name, name).child(pick(("texture", kind as usize), name, on, face, cx).on_click(choose(hub, cx, move |h, _| if h.c.texture != kind { h.c.texture = kind; h.body.chimes.play(Chime::Pick); })))
    }));
    let style = menu("style", &STYLES, c.mono as usize, hub, cx, |h, i, _| h.c.mono = i == 1);
    let color = kit::group(t!("Color"), None, vec![
        row(mark!("Estilo"), t!("Blanco y negro es plata líquida con grano. Sigue la música igual que en color."), style, cx),
        dim(row(mark!("Cambiar con su expresión"), t!("Los colores siguen su ánimo."), adaptive, cx)),
        dim(row(mark!("Paleta"), t!("Una paleta fija, sea cual sea su ánimo."), palettes.into_any_element(), cx)),
        row(mark!("Textura"), "", texture.into_any_element(), cx),
    ], "", cx);

    let bust = toggle("bust", c.bust, hub, window, cx, |h, on| h.c.bust = on);
    let sizes = div().flex().gap(px(4.0)).children(SIZES.into_iter().enumerate().map(|(i, (size, name, _))| {
        let (on, name) = ((c.spot.size - size).abs() < 0.01, bruh_lang::tr(name));
        tip(name, name).child(pick(("size", i), name, on, person_icon(7.0 + 7.0 * size, if on { l.ink } else { l.soft }), cx)
            .on_click(choose(hub, cx, move |h, cx| if h.c.spot.size != size { h.before = None; h.c.spot.size = size; h.body.chimes.play(Chime::Pick); h.restand(cx); })))
    }));
    let mut places: Vec<Perch> = EDGES.to_vec();
    if !places.contains(&c.spot.perch) { places.push(c.spot.perch); }
    let places = div().flex().gap(px(4.0)).children(places.into_iter().enumerate().map(|(i, perch)| {
        let on = c.spot.perch == perch;
        tip(perch.title(), perch.title()).child(pick(("perch", i), perch.title(), on, perch_icon(perch, if on { l.ink } else { l.soft }), cx)
            .on_click(choose(hub, cx, move |h, _| if h.c.spot.perch != perch { h.before = None; h.c.spot.perch = perch; h.body.chimes.play(Chime::Pick); h.place_person(true); h.react(Mood::Warm); })))
    }));
    let screen = kit::group(t!("En pantalla"), None, vec![
        row(mark!("Mostrar busto"), t!("Apagado, solo se ve la cabeza."), bust, cx),
        row(mark!("Tamaño"), "", sizes.into_any_element(), cx),
        row(mark!("Posición"), t!("También puedes arrastrarlo. Cerca de un borde se pega a él."), places.into_any_element(), cx),
    ], "", cx);

    let keys = crate::hotkeys::of(crate::hotkeys::Act::Toggle).map_or(t!("No tiene").into(), |k| k.caps());
    let hide = kit::button("hide-now", t!("Esconder ahora"), false, cx).when(!c.on, |d| d.opacity(0.45)).on_click(choose(hub, cx, |h, cx| h.put_away(cx)));
    let places_to_hide = menu("hideout", &HIDEOUT_NAMES, hideout, hub, cx, |h, i, cx| h.hide_in(HIDEOUTS[i].0, cx));
    let hiding = kit::group(t!("Esconder"), None, vec![
        row(mark!("Se esconde en"), "", places_to_hide, cx),
        row(mark!("Esconder y traer de vuelta"), "", div().flex().items_center().gap(px(10.0)).child(kit::caps(&keys, cx)).child(hide).into_any_element(), cx)], t!("Escondido, sigue avisándote cuando termina algo. También puedes escribirle «escóndete»."), cx);

    let shapes = figures(hub, c.shape, thumbs, cx);
    let shapes = shapes.when(found == Some("Forma"), |d| d.bg(kit::accent(cx).opacity(0.18)));
    div().w_full().flex().flex_col().gap(px(22.0)).child(kit::group(t!("Forma"), None, vec![shapes.into_any_element()], "", cx)).child(color).child(screen).child(hiding).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{LOOKS, disc};
    #[test]
    fn a_swatch_is_round() {
        let (pixels, n) = disc(&LOOKS[0], 48);
        assert_eq!(n, 48);
        assert_eq!(pixels[3], 0);
        assert_eq!(pixels[((24 * 48 + 24) * 4 + 3) as usize], 255);
    }
}
