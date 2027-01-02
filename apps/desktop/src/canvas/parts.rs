//! The components of a canvas in the inspector: the looks each one has, where they are used and putting them in a design; and what the
//! review of a design found.
use super::{inspector::{choice, label}, shot::{self, Issue}, studio::{Aim, Pick}, *};
use crate::{look::*, room::Room, typing::menu::Entry};
use bruh_core::board::{Board, Kind, Part, Piece, design::Format, layers};
use serde_json::json;

fn small(id: impl Into<ElementId>, icon: &'static str, words: impl Into<SharedString>, cx: &mut Context<Room>, run: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> AnyElement {
    let l = Look::of(cx);
    div().id(id).h(px(28.0)).flex_none().px(px(5.0)).flex().items_center().gap(px(7.0)).rounded(corner::SMALL).text_size(px(12.0)).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.06)))
        .child(glyph(icon, 13.0, l.soft).flex_none()).child(div().min_w_0().truncate().child(words.into())).on_click(cx.listener(move |room, _, window, cx| run(room, window, cx))).into_any_element()
}
/// A name that no other component has.
pub fn fresh(board: &Board, name: &str) -> String {
    let had = board.parts();
    (1..).map(|i| if i == 1 { name.to_owned() } else { format!("{name} {i}") }).find(|n| !had.contains(n)).unwrap()
}
fn look(board: &Board, name: &str, variant: &str) -> Option<Piece> { board.variants(name).into_iter().find(|p| p.part.as_ref().is_some_and(|x| x.variant == variant)).cloned() }

/// Puts a look of a component in a design: in place of an element, after it or at the end.
fn place(room: &mut Room, into: &str, n: usize, how: &'static str, name: &str, variant: &str, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let (Some(to), Some(part)) = (s.board.piece(into).cloned(), look(&s.board, name, variant)) else { return };
    shot::call(room, format!("put({},{n},{},{},{},{})", json!(to.html), json!(how), json!(part.html), json!(name), json!(variant)), cx, move |room, html, cx| {
        let Some(s) = &mut room.parts.canvas.studio else { return };
        // It changed meanwhile: what came back is of a design that is no more.
        if html.is_empty() || s.board.piece(&to.id).is_none_or(|p| p.html != to.html || p.locked) || s.busy(&to.id) { s.notice = t!("No se pudo poner el componente").into(); }
        else { s.rewrite(&to.id, t!("Poner un componente"), html); }
        cx.notify();
    });
}
/// Every use of that look takes how the component is now, each with its own words.
fn renew(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let Some(piece) = s.board.piece(id).cloned() else { return };
    let Some(part) = piece.part.clone() else { return };
    let to: Vec<Piece> = users(&s.board, &part).into_iter().filter(|p| !p.locked && !s.busy(&p.id)).cloned().collect();
    if to.is_empty() { return; }
    let pages: Vec<&String> = to.iter().map(|p| &p.html).collect();
    shot::call(room, format!("JSON.stringify({}.map(h=>put(h,0,'all',{},{},{})))", json!(pages), json!(piece.html), json!(part.name), json!(part.variant)), cx, move |room, all, cx| {
        let Some(s) = &mut room.parts.canvas.studio else { return };
        let next: Vec<String> = serde_json::from_str(&all).unwrap_or_default();
        if next.len() != to.len() { s.notice = t!("No se pudo poner el componente").into(); return cx.notify(); }
        s.edit(t!("Actualizar los usos"), |b| for (old, html) in to.iter().zip(next) {
            if let Some(p) = b.piece_mut(&old.id).filter(|p| p.html == old.html && !html.is_empty() && p.html != html) { p.renew(super::studio::BY_HAND, |p| (p.html, p.swift) = (html, None)); }
        });
        cx.notify();
    });
}
fn users<'a>(board: &'a Board, part: &Part) -> Vec<&'a Piece> {
    board.pieces.iter().filter(|p| p.kind == Kind::Page && p.part.as_ref() != Some(part) && layers::uses(&p.html).iter().any(|u| u.name == part.name && u.variant == part.variant)).collect()
}
fn count(board: &Board, part: &Part) -> usize { users(board, part).iter().map(|p| layers::uses(&p.html).iter().filter(|u| u.name == part.name && u.variant == part.variant).count()).sum() }

/// Another look beside this one, to change it.
pub fn variant(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let Some(piece) = s.board.piece(id).cloned() else { return };
    let Some(part) = piece.part.clone() else { return };
    let had: Vec<String> = s.board.variants(&part.name).iter().filter_map(|p| p.part.as_ref().map(|x| x.variant.clone())).collect();
    let name = (2..).map(|i| tf!("Variante {n}", n = i)).find(|n| !had.contains(n)).unwrap();
    let mut twin = piece.clone();
    (twin.id, twin.versions, twin.now, twin.locked) = (bruh_core::model::id(), vec![], None, false);
    twin.name = format!("{} · {name}", part.name);
    twin.part = Some(Part { name: part.name, variant: name });
    (twin.x, twin.y) = s.board.under(&piece.id, twin.w, twin.h);
    let new = twin.id.clone();
    s.edit(t!("Nueva variante"), |b| b.pieces.push(twin));
    s.select(Some(Pick::of(&new)));
    s.aim = Some(Aim::Piece(new));
    cx.notify();
}
fn go(room: &mut Room, id: &str, cx: &mut Context<Room>) { if let Some(s) = &mut room.parts.canvas.studio { s.select(Some(Pick::of(id))); s.aim = Some(Aim::Piece(id.into())); } cx.notify(); }

/// Every look of every component, to choose one.
fn list(room: &Room, me: &WeakEntity<Room>, only: Option<&str>, on: Option<&str>, run: impl Fn(&mut Room, &str, &str, &mut Context<Room>) + Clone + 'static) -> Vec<Entry> {
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let mut all = vec![];
    for name in s.board.parts().into_iter().filter(|n| only.is_none_or(|o| o == n)) {
        all.push(Entry::header(name.clone()));
        for v in s.board.variants(&name).into_iter().filter_map(|p| p.part.as_ref()) {
            let (me, name, variant, run) = (me.clone(), name.clone(), v.variant.clone(), run.clone());
            all.push(Entry::row(v.variant.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| run(room, &name, &variant, cx)); }).on(on == Some(v.variant.as_str())));
        }
    }
    all
}

/// The part of the inspector about components, for a design or for the element that is picked in it.
pub fn draw(room: &mut Room, piece: &Piece, n: Option<usize>, mut body: Stateful<Div>, cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    let Some(s) = &room.parts.canvas.studio else { return body };
    let any = !s.board.parts().is_empty();
    let me = cx.entity().downgrade();
    let id = piece.id.clone();
    if let Some(n) = n {
        body = body.child(label(t!("Componente"), &l));
        let used = layers::uses(&piece.html).into_iter().find(|u| u.n == n);
        let found = used.as_ref().and_then(|u| look(&s.board, &u.name, &u.variant).or_else(|| s.board.variants(&u.name).first().map(|p| (*p).clone())));
        return match (used, found) {
            (Some(u), Some(main)) => {
                let (of, name) = (id.clone(), u.name.clone());
                let (now, to) = (u.variant.clone(), main.id.clone());
                body.child(choice("part-variant", t!("Cambiar de variante"), format!("{} · {}", u.name, u.variant), cx, move |_, cx| {
                    let (of, name, now) = (of.clone(), name.clone(), now.clone());
                    me.update(cx, |room, cx| list(room, &cx.entity().downgrade(), Some(&name), Some(&now), move |room, name, v, cx| place(room, &of, n, "over", name, v, cx))).unwrap_or_default()
                })).child(small("part-go", "arrow.turn.up.right", t!("Ir al componente"), cx, move |room, _, cx| go(room, &to, cx)))
            }
            _ => {
                if piece.part.is_none() { body = body.child(small("part-make", "square.on.square.dashed", t!("Crear un componente con esto"), cx, |room, _, cx| shot::component(room, cx))); }
                if any { body = body.child(div().pt(px(4.0)).child(choice("part-after", t!("Poner un componente"), t!("Poner uno después").into(), cx, move |_, cx| {
                    let of = id.clone();
                    me.update(cx, |room, cx| list(room, &cx.entity().downgrade(), None, None, move |room, name, v, cx| place(room, &of, n, "after", name, v, cx))).unwrap_or_default()
                }))); }
                body
            }
        };
    }
    match &piece.part {
        Some(part) => {
            let looks: Vec<(String, String)> = s.board.variants(&part.name).iter().map(|p| (p.id.clone(), p.part.as_ref().unwrap().variant.clone())).collect();
            let uses = count(&s.board, part);
            body = body.child(label(t!("Variantes"), &l));
            for (i, (to, name)) in looks.into_iter().enumerate() {
                let on = to == id;
                body = body.child(div().id(("part-look", i)).h(px(28.0)).flex_none().px(px(5.0)).flex().items_center().rounded(corner::SMALL).text_size(px(12.0)).cursor_pointer().when(on, |d| d.bg(l.ink.opacity(0.08)).font_weight(FontWeight::MEDIUM)).hover(|s| s.bg(l.ink.opacity(0.08)))
                    .child(div().min_w_0().truncate().child(name)).on_click(cx.listener(move |room, _, _, cx| go(room, &to, cx))));
            }
            let of = id.clone();
            body = body.child(small("part-new", "plus", t!("Nueva variante"), cx, move |room, _, cx| variant(room, &of, cx)));
            if uses > 0 { let of = id.clone(); body = body.child(small("part-renew", "arrow.counterclockwise", if uses == 1 { t!("Actualizar donde se usa").to_owned() } else { tf!("Actualizar los {n} sitios donde se usa", n = uses) }, cx, move |room, _, cx| renew(room, &of, cx))); }
            let (name, look) = (part.name.clone(), part.variant.clone());
            body.child(div().pt(px(4.0)).child(choice("part-into", t!("Poner en un diseño"), t!("Poner en un diseño").into(), cx, move |_, cx| {
                let (name, look) = (name.clone(), look.clone());
                me.update(cx, |room, cx| {
                    let me = cx.entity().downgrade();
                    let pages: Vec<(String, String)> = room.parts.canvas.studio.iter().flat_map(|s| s.board.pieces.iter()).filter(|p| p.kind == Kind::Page && p.part.is_none() && !p.html.is_empty()).map(|p| (p.id.clone(), p.name.clone())).collect();
                    if pages.is_empty() { return vec![Entry::header(t!("Todavía no hay otro diseño"))]; }
                    pages.into_iter().map(|(to, title)| { let (me, name, look) = (me.clone(), name.clone(), look.clone()); Entry::row(title, move |_, cx| { let _ = me.update(cx, |room, cx| place(room, &to, 0, "end", &name, &look, cx)); }) }).collect()
                }).unwrap_or_default()
            })))
        }
        None if Format::of(piece.w) == Format::Component => body.child(label(t!("Componente"), &l)).child(small("part-turn", "square.on.square.dashed", t!("Convertir en componente"), cx, move |room, _, cx| {
            if let Some(s) = &mut room.parts.canvas.studio {
                let Some(name) = s.board.piece(&id).map(|p| fresh(&s.board, &p.name)) else { return };
                s.update(&id, Some(t!("Convertir en componente")), |p| p.part = Some(Part { name, variant: t!("Base").into() }));
            }
            cx.notify();
        })),
        None if any => body.child(label(t!("Componente"), &l)).child(choice("part-end", t!("Poner un componente"), t!("Poner uno al final").into(), cx, move |_, cx| {
            let of = id.clone();
            me.update(cx, |room, cx| list(room, &cx.entity().downgrade(), None, None, move |room, name, v, cx| place(room, &of, 0, "end", name, v, cx))).unwrap_or_default()
        })),
        None => body,
    }
}

// MARK: The review

fn trim(v: f64) -> String { format!("{}", (v * 10.0).floor() / 10.0) }
fn told(i: &Issue) -> String {
    match i.kind.as_str() {
        "contrast" => tf!("Contraste {is}, pide {need}", is = trim(i.is), need = trim(i.need)), "alt" => t!("Imagen sin descripción").into(), "name" => t!("Botón o enlace sin nombre").into(), "label" => t!("Campo sin etiqueta").into(),
        "tap" => tf!("Zona de toque de {n} px", n = i.is), "heading" => tf!("Título de nivel {is} donde toca el {need}", is = i.is, need = i.need), "lang" => t!("Falta el idioma de la página").into(),
        "wide" => tf!("Se sale {n} px de la página", n = i.is), "cut" => t!("Texto cortado").into(), "over" => t!("Texto encima de otro").into(), "empty" => t!("Caja vacía").into(),
        "tiny" => tf!("Letra de {n} px", n = trim(i.is)), "corner" => tf!("Esquina de {is} px, encaja con {need}", is = i.is, need = i.need), "sizes" => tf!("{n} tamaños de letra distintos", n = i.is), other => other.into(),
    }
}
/// The review for a model, in the words of the tools. Nothing when there is nothing to say.
pub fn report(html: &str, all: &[Issue]) -> Option<String> {
    if all.is_empty() { return None; }
    let lines: Vec<String> = all.iter().take(20).map(|i| {
        let at = i.n.and_then(|n| layers::layer_at(html, n)).map(|l| format!("{l}: ")).unwrap_or_default();
        let what = match i.kind.as_str() {
            "contrast" => format!("contraste {} y hacen falta {}{}", i.is, i.need, if i.fix.is_empty() { String::new() } else { format!(", con {} bastaría", i.fix) }), "alt" => "imagen sin alt".into(), "name" => "botón o enlace sin nombre".into(),
            "label" => "campo sin etiqueta".into(), "tap" => format!("zona de toque de {} px, mínimo {}", i.is, i.need), "heading" => format!("h{} donde toca h{}", i.is, i.need), "lang" => "falta lang en <html>".into(),
            "wide" => format!("se sale {} px por la derecha de la página", i.is), "cut" => "su texto no cabe en su caja y se ve cortado o se sale".into(), "over" => "su texto cae encima de otro texto".into(), "empty" => "caja grande vacía de un solo color: ponle su contenido o quítala".into(),
            "tiny" => format!("letra de {} px, mínimo {}", i.is, i.need), "corner" => format!("radio de {} px dentro de otra esquina: para seguirla, {} px", i.is, i.need), "sizes" => format!("{} tamaños de letra distintos en la página: con {} o menos se lee como un sistema", i.is, i.need), k => k.to_owned(),
        };
        format!("- {at}{what}")
    }).collect();
    Some(format!("Revisión medida del diseño. Arregla lo que no sea a propósito:\n{}", lines.join("\n")))
}
pub fn review(room: &mut Room, piece: &Piece, mut body: Stateful<Div>, cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    let Some(all) = room.parts.canvas.ui.shots.review(&piece.id).map(<[Issue]>::to_vec) else { return body };
    body = body.child(label(t!("Revisión"), &l));
    if all.is_empty() {
        return body.child(div().h(px(26.0)).flex_none().px(px(5.0)).flex().items_center().gap(px(7.0)).text_size(px(12.0)).text_color(l.soft).child(glyph("checkmark", 13.0, l.soft)).child(t!("Sin problemas a la vista")));
    }
    for (i, issue) in all.iter().take(12).enumerate() {
        let (id, n) = (piece.id.clone(), issue.n);
        let mut row = div().id(("review", i)).min_h(px(28.0)).flex_none().px(px(5.0)).flex().items_center().gap(px(7.0)).rounded(corner::SMALL).text_size(px(12.0)).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.06)))
            .child(div().flex_1().min_w_0().truncate().child(told(issue)))
            .on_click(cx.listener(move |room, _, _, cx| {
                let named = n.and_then(|n| room.parts.canvas.ui.shots.element(&id, n)).map(|e| (e.tag.clone(), e.name.clone())).unwrap_or_default();
                if let (Some(n), Some(s)) = (n, &mut room.parts.canvas.studio) { s.select(Some(Pick { piece: id.clone(), n: Some(n), tag: named.0, name: named.1 })); }
                cx.notify();
            }));
        if !issue.fix.is_empty() {
            let (id, fix) = (piece.id.clone(), issue.fix.clone());
            row = row.child(div().id(("review-fix", i)).flex_none().h(px(20.0)).px(px(8.0)).flex().items_center().rounded(crate::look::corner::SMALL).bg(l.ink.opacity(0.08)).hover(|s| s.bg(l.ink.opacity(0.14))).text_size(text::SMALL).font_weight(FontWeight::MEDIUM).child(t!("Arreglar"))
                .on_click(cx.listener(move |room, _, _, cx| {
                    cx.stop_propagation();
                    let Some(s) = &mut room.parts.canvas.studio else { return };
                    let layer = n.and_then(|n| layers::layer_at(&s.board.piece(&id)?.html, n));
                    if let Some(layer) = layer { if let Err(why) = s.by_hand(&id, &[layers::Op::SetStyles { layer, styles: serde_json::Map::from_iter([("color".to_owned(), json!(fix))]) }]) { s.notice = why; } }
                    cx.notify();
                })));
        }
        body = body.child(row);
    }
    if all.len() > 12 { body = body.child(div().px(px(5.0)).pt(px(3.0)).text_size(text::SMALL).text_color(l.soft).child(tf!("y {n} más", n = all.len() - 12))); }
    let (name, words) = (piece.name.clone(), report(&piece.html, &all).unwrap_or_default());
    body.child(small("review-ask", "text.bubble", t!("Pedir que lo arregle"), cx, move |room, window, cx| {
        room.fields.write(format!("{}\n\n{words}", tf!("Arregla esto en «{name}», del lienzo:", name = name)), window, cx);
        cx.notify();
    }))
}

#[cfg(test)]
mod tests {
    use super::{Board, Issue, Kind, Part, Piece, count, fresh, report};
    fn part(name: &str, look: &str, html: &str) -> Piece { let mut p = Piece::new(Kind::Page, name, 0.0, 0.0, 480.0, 100.0); p.html = html.into(); p.part = Some(Part { name: name.into(), variant: look.into() }); p }
    #[test]
    fn a_component_knows_where_it_is_used() {
        let mut b = Board::default();
        b.pieces.push(part("Botón", "Base", "<body><a data-component=\"Botón\" data-variant=\"Base\">x</a></body>"));
        let mut page = Piece::new(Kind::Page, "Inicio", 0.0, 0.0, 1280.0, 832.0);
        page.html = "<body><a data-component=\"Botón\" data-variant=\"Base\">Uno</a><a data-component=\"Botón\" data-variant=\"Base\">Dos</a><a data-component=\"Botón\" data-variant=\"Otra\">Tres</a></body>".into();
        b.pieces.push(page);
        // Its own piece does not count as a use.
        assert_eq!(count(&b, b.pieces[0].part.as_ref().unwrap()), 2);
        assert_eq!((fresh(&b, "Botón"), fresh(&b, "Tarjeta")), ("Botón 2".into(), "Tarjeta".into()));
    }
    #[test]
    fn the_review_names_the_layers() {
        let html = "<!doctype html><html><body><p id=\"nota\">x</p></body></html>";
        let said = report(html, &[Issue { n: Some(0), kind: "contrast".into(), is: 2.9, need: 4.5, fix: "#444444".into() }]).unwrap();
        assert!(said.contains("nota: contraste 2.9 y hacen falta 4.5, con #444444 bastaría"), "{said}");
        let said = report(html, &[Issue { n: Some(0), kind: "wide".into(), is: 40.0, need: 0.0, fix: String::new() }, Issue { n: None, kind: "sizes".into(), is: 12.0, need: 7.0, fix: String::new() }]).unwrap();
        assert!(said.contains("nota: se sale 40 px") && said.contains("- 12 tamaños"), "{said}");
        assert!(report(html, &[]).is_none());
    }
}
