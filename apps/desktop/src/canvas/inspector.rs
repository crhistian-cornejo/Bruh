//! The measures of what is chosen, at the right of the canvas: where it is, how big, lining up and sharing out, and for one piece
//! its shape and its versions, which the box under it then leaves out.
use super::{hand, machines, menus, parts, studio::Studio, view::{hover, menu_button, paint}, *};
use crate::{look::*, room::Room, speech::Edge, typing::menu::Entry};
use bruh_core::board::{Kind, Piece, arrange::{self, Align, Axis, Handle}, design};

pub const WIDE: f32 = 264.0;

/// What the four fields were last given, and for which pieces: what was typed goes to those, whatever is chosen by then.
#[derive(Default)]
pub struct Typed { of: Vec<String>, shown: [String; 4] }

fn number(said: &str) -> Option<f64> { said.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(-1_000_000.0, 1_000_000.0).round()) }

/// X, Y, width and height of the box around them.
fn measures(s: &Studio, ids: &[String]) -> Option<[f64; 4]> { arrange::bounds(&s.rects(ids)).map(|r| [r.0, r.1, r.2, r.3]) }

/// Keeps the fields with what is chosen, without stepping on what is being typed.
fn sync(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let ids = s.chosen();
    let Some(values) = measures(s, &ids) else { return };
    let Some(fields) = room.parts.canvas.ui.fields.as_ref().map(|f| f.frame.clone()) else { return };
    let other = room.parts.canvas.ui.typed.of != ids;
    for (i, field) in fields.iter().enumerate() {
        let next = format!("{}", values[i].round() as i64);
        let now = field.read(cx).value().to_string();
        let typed = &mut room.parts.canvas.ui.typed.shown[i];
        if other || now == *typed {
            *typed = next.clone();
            if now != next { field.update(cx, |f, cx| f.set_value(next, window, cx)); }
        }
    }
    room.parts.canvas.ui.typed.of = ids;
}

/// Applies what was typed, each field that changed as one step.
pub fn commit(room: &mut Room, cx: &mut Context<Room>) {
    hand::commit(room, cx);
    let Some(fields) = room.parts.canvas.ui.fields.as_ref().map(|f| f.frame.clone()) else { return };
    for (i, field) in fields.iter().enumerate() {
        let said = field.read(cx).value().to_string();
        if said == room.parts.canvas.ui.typed.shown[i] { continue; }
        room.parts.canvas.ui.typed.shown[i] = said.clone();
        let (Some(v), Some(s)) = (number(&said), &mut room.parts.canvas.studio) else { continue };
        set(s, &room.parts.canvas.ui.typed.of, i, v);
        cx.notify();
    }
}
/// One measure of the box around those pieces: it is moved, or resized from its top left corner.
fn set(s: &mut Studio, of: &[String], field: usize, v: f64) {
    let ids = s.loose(of);
    let was = s.rects(&ids);
    let Some(group) = arrange::bounds(&was) else { return };
    let to = match field {
        0 => (v, group.1, group.2, group.3),
        1 => (group.0, v, group.2, group.3),
        _ => {
            let size = v.max(arrange::LEAST);
            let keep = ids.iter().any(|id| s.board.piece(id).is_some_and(Piece::made));
            arrange::resize(group, Handle(1, 1), if field == 2 { (size - group.2, 0.0) } else { (0.0, size - group.3) }, keep, arrange::LEAST)
        }
    };
    let next = arrange::scale(&was, group, to);
    s.reframe(if field < 2 { t!("Mover") } else { t!("Cambiar el tamaño") }, &ids, &next);
}
/// The arrows in one of the fields add one, or ten with Shift. `false` when none of them has the keyboard.
pub fn arrows(room: &mut Room, key: &str, shift: bool, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let by = match key { "up" => 1.0, "down" => -1.0, _ => return false } * if shift { 10.0 } else { 1.0 };
    if hand::arrows(room, by, window, cx) { return true; }
    let Some(field) = room.parts.canvas.ui.fields.as_ref().and_then(|f| f.frame.iter().find(|x| x.read(cx).focus_handle(cx).is_focused(window)).cloned()) else { return false };
    let Some(v) = number(&field.read(cx).value()) else { return true };
    field.update(cx, |f, cx| f.set_value(format!("{}", (v + by) as i64), window, cx));
    commit(room, cx);
    true
}

fn section(l: &Look) -> Div { div().flex_none().mt(px(16.0)).mx(px(-14.0)).px(px(14.0)).pt(px(6.0)).h(px(44.0)).border_t_1().border_color(l.ink.opacity(0.09)).flex().items_center().text_size(px(12.5)).font_weight(FontWeight::MEDIUM) }
/// What the fields under it are.
pub fn caption(words: &'static str, l: &Look) -> Div { div().flex_none().pt(px(9.0)).pb(px(4.0)).text_size(px(11.0)).text_color(l.soft).child(words) }
pub fn label(words: &'static str, l: &Look) -> Div { section(l).child(words) }
/// The title of a part that can be folded, and whether it is open.
pub fn fold(room: &Room, key: &'static str, words: &'static str, cx: &mut Context<Room>) -> (AnyElement, bool) {
    let l = Look::of(cx);
    let open = !room.parts.canvas.ui.folded.contains(key);
    let head = section(&l).id(SharedString::from(format!("fold-{key}"))).cursor_pointer().child(div().flex_1().child(words)).child(glyph(if open { "chevron-down" } else { "chevron-right" }, 11.0, l.soft))
        .on_click(cx.listener(move |room, _, _, cx| { let all = &mut room.parts.canvas.ui.folded; if !all.remove(key) { all.insert(key); } cx.notify(); }));
    (head.into_any_element(), open)
}
/// What something is, and at its right how it is changed.
pub fn line(name: &'static str, control: AnyElement, l: &Look) -> Div { div().flex_none().pt(px(6.0)).flex().items_center().justify_between().gap(px(8.0)).child(div().text_size(px(11.5)).text_color(l.soft).child(name)).child(control) }

/// One of the buttons that line up or share out.
fn tool(id: &'static str, icon: &'static str, name: &'static str, cx: &mut Context<Room>, run: fn(&mut Studio)) -> AnyElement {
    let ink = paint(cx).ink;
    hover(id, name, "", Edge::Trailing, cx, move |s| div().size(px(28.0 * s)).flex().items_center().justify_center().child(glyph(icon, 15.0, ink)))
        .click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { run(s); } cx.notify(); })).done().into_any_element()
}

/// A value with a menu to change it.
pub fn choice(id: &'static str, name: &'static str, words: String, cx: &mut Context<Room>, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static) -> AnyElement {
    let l = Look::of(cx);
    div().flex().child(menu_button(id, name, Edge::Leading, false, cx, entries, div().h(px(26.0)).px(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.06)).text_size(px(11.5)).font_weight(FontWeight::MEDIUM).whitespace_nowrap()
        .child(words).child(glyph("chevron.down", 10.0, l.soft).bold(true)))).into_any_element()
}

/// The same as wide as the fields.
pub fn wide(id: &'static str, name: &'static str, words: String, cx: &mut Context<Room>, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static) -> AnyElement {
    let l = Look::of(cx);
    div().flex_none().child(menu_button(id, name, Edge::Leading, false, cx, entries, div().h(px(28.0)).w(px(WIDE - 29.0)).pl(px(9.0)).pr(px(10.0)).flex().items_center().justify_between().rounded(crate::look::corner::ROW).border_1().border_color(l.ink.opacity(0.12)).bg(l.ink.opacity(0.055)).text_size(px(12.0)).whitespace_nowrap()
        .child(div().min_w_0().truncate().child(words)).child(glyph("chevron.down", 10.0, l.soft).bold(true)))).into_any_element()
}

pub fn draw(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Div {
    sync(room, window, cx);
    let l = Look::of(cx);
    let Some(s) = &room.parts.canvas.studio else { return div() };
    let ids = s.chosen();
    let one = (ids.len() == 1).then(|| s.board.piece(&ids[0])).flatten().cloned();
    let pick = s.pick.clone().filter(|p| p.n.is_some() && one.as_ref().is_some_and(|x| x.id == p.piece && x.kind == Kind::Page && !x.empty()));
    let free = s.loose(&ids);
    let locked = ids.iter().filter(|id| s.board.piece(id).is_some_and(|p| p.locked)).count();
    let (title, icon) = match &one { Some(_) if pick.is_some() => { let p = pick.as_ref().unwrap(); (if p.name.is_empty() { format!("<{}>", p.tag) } else { p.name.clone() }, "cursorarrow.rays") } Some(x) => (x.kind.named().to_owned(), x.kind.symbol()), None => (tf!("{n} elegidas", n = ids.len()), "layers") };
    let head = div().h(px(38.0)).flex_none().pl(px(14.0)).pr(px(8.0)).flex().items_center().gap(px(7.0))
        .child(glyph(icon, 13.0, l.soft).flex_none()).child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(title));
    let mut body = div().id("canvas-inspector-rows").flex_1().min_h_0().flex().flex_col().px(px(14.0)).pb(px(14.0)).overflow_y_scroll();
    if locked > 0 {
        let all = ids.clone();
        body = body.child(div().pt(px(4.0)).flex().items_center().gap(px(8.0)).text_size(text::NOTE).text_color(l.soft)
            .child(glyph("lock", 13.0, l.soft).flex_none()).child(div().flex_1().min_w_0().child(t!("Está bloqueada")))
            .child(button("canvas-unlock", t!("Desbloquear"), false, cx).on_click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.lock(&all, false); } cx.notify(); }))));
    }
    // An element of a design has its own page here: where the design is on the canvas is not about it.
    if let (Some(pick), Some(piece)) = (&pick, &one) {
        let of = piece.clone();
        body = hand::element(room, pick, body, window, cx);
        return panel(head, parts::draw(room, &of, pick.n, body, cx));
    }
    if let Some(fields) = room.parts.canvas.ui.fields.as_ref().map(|f| f.frame.clone()) {
        let cell = |i: usize, name: &'static str, said: &'static str| TextField::new(&fields[i], cx).words(12.0).disabled(free.is_empty()).label(said).flex_1().min_w_0().pr(px(4.0)).gap(px(6.0)).h(px(28.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.055))
            .when(free.is_empty(), |d| d.opacity(0.5))
            .child(div().flex_none().text_size(text::SMALL).text_color(l.soft).child(name))
            .on_key_down(cx.listener(|room, e: &KeyDownEvent, window, cx| if e.keystroke.key == "escape" {
                // Back to what it was, and the keys to the canvas.
                cx.stop_propagation();
                room.parts.canvas.ui.typed = Typed::default();
                if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); }
                cx.notify();
            }));
        let (place, measure) = (div().flex().gap(px(6.0)).child(cell(0, "X", "X")).child(cell(1, "Y", "Y")), div().flex().gap(px(6.0)).child(cell(2, "W", t!("Ancho"))).child(cell(3, "H", t!("Altura"))));
        if let Some(x) = &one {
            let name = super::header::name_field(room, &x.id, &x.name, 12.0, window, cx);
            body = body.child(caption(t!("Nombre"), &l).pt(px(0.0))).child(div().h(px(28.0)).flex_none().px(px(9.0)).flex().items_center().overflow_hidden().rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.055)).child(name));
        }
        body = body.child(caption(t!("Posición"), &l)).child(place);
        if let Some(piece) = one.as_ref().filter(|x| x.kind == Kind::Page && !x.empty() && design::Format::of(x.w) != design::Format::Component && x.part.is_none()) {
            let (me, of) = (cx.entity().downgrade(), piece.clone());
            body = body.child(caption(t!("Pantalla"), &l)).child(wide("canvas-screen", t!("Pantalla"), machines::called(piece), cx, move |_, _| machines::sizes(&me, &of)));
        }
        body = body.child(caption(t!("Tamaño"), &l)).child(measure);
    }
    // Lining up takes two and sharing out three: before that they would only be something faint in the way.
    if free.len() > 1 {
        body = body.child(label(t!("Alinear"), &l))
            .child(div().flex().justify_between()
                .child(tool("align-left", "align-left", t!("Alinear a la izquierda"), cx, |s| s.align(Align::Left)))
                .child(tool("align-center", "align-center-horizontal", t!("Centrar en horizontal"), cx, |s| s.align(Align::Center)))
                .child(tool("align-right", "align-right", t!("Alinear a la derecha"), cx, |s| s.align(Align::Right)))
                .child(tool("align-top", "align-top", t!("Alinear arriba"), cx, |s| s.align(Align::Top)))
                .child(tool("align-middle", "align-center-vertical", t!("Centrar en vertical"), cx, |s| s.align(Align::Middle)))
                .child(tool("align-bottom", "align-bottom", t!("Alinear abajo"), cx, |s| s.align(Align::Bottom))));
    }
    if free.len() > 2 {
        body = body.child(label(t!("Distribuir"), &l)).child(div().flex().gap(px(6.0))
            .child(tool("distribute-x", "distribute-horizontal", t!("Distribuir en horizontal"), cx, |s| s.distribute(Axis::X)))
            .child(tool("distribute-y", "distribute-vertical", t!("Distribuir en vertical"), cx, |s| s.distribute(Axis::Y))));
    }
    let Some(piece) = one else { return panel(head, body) };
    if piece.made() || piece.kind == Kind::Film {
        let list: &'static [&'static str] = match piece.kind { Kind::Video => &design::CLIPS, Kind::Film => &design::FILMS, _ => &design::RATIOS };
        let (me, id, now) = (cx.entity().downgrade(), piece.id.clone(), piece.ratio.clone());
        body = body.child(line(t!("Proporción"), choice("canvas-ratio", t!("Proporción"), piece.ratio.clone(), cx, move |_, _| list.iter().map(|r| {
            let (r, me, id): (&'static str, _, _) = (r, me.clone(), id.clone());
            Entry::row(format!("{r}  {}", design::named(r)), move |_, cx| { let _ = me.update(cx, |room, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.update(&id, Some(t!("Cambiar la proporción")), |p| p.shape(r)); } cx.notify(); }); }).on(now == r)
        }).collect()), &l));
    }
    if !piece.label().is_empty() {
        let (me, id) = (cx.entity().downgrade(), piece.id.clone());
        body = body.child(line(t!("Versión"), choice("canvas-inspector-version", t!("Volver a otra versión o compararlas"), piece.label(), cx,
            move |_, cx| me.update(cx, |room, cx| menus::versions(room, &id, cx)).unwrap_or_default()), &l));
    }
    if piece.kind == Kind::Page && !piece.empty() {
        body = hand::variables(room, &piece, body, window, cx);
        body = parts::draw(room, &piece, None, body, cx);
        body = parts::review(room, &piece, body, cx);
        let (me, id) = (cx.entity().downgrade(), piece.id.clone());
        body = body.child(section(&l).child(div().flex_1().child(t!("Exportar"))).child(menu_button("canvas-inspector-export", t!("Exportar"), Edge::Trailing, true, cx, move |_, _| menus::exports(&me, &id), div().size(px(26.0)).flex().items_center().justify_center().child(glyph("plus", 14.0, l.soft)))));
    }
    panel(head, body)
}
fn panel(head: Div, body: Stateful<Div>) -> Div { div().h_full().w(px(WIDE)).flex_none().flex().flex_col().child(head).child(body) }
