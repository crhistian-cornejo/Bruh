//! A diagram written as Mermaid, drawn with the ink of the text. The boxes and the lines come from `bruh_diagram`; here they are
//! only painted, in the window or on the page that is saved. Its code is one press away.
use super::{Answer, chart, code::Code, ink::{Page, Path, Sheet}, table};
use crate::look::*;
use bruh_diagram::{Drawing, LETTER, LINE, SMALL, Shape, Tip};
use gpui::{prelude::*, *};
use gpui_component::menu::{ContextMenuExt, PopupMenuItem};
use std::rc::Rc;

pub struct Diagram {
    pub made: Rc<Drawing>, pub code: Code, coded: bool,
    wide: Rc<std::cell::Cell<f32>>, scroll: ScrollHandle,
}
impl Diagram {
    pub fn new(made: Drawing, text: String) -> Diagram { Diagram { made: Rc::new(made), code: Code::new(text, "mermaid"), coded: false, wide: Default::default(), scroll: ScrollHandle::new() } }
}
/// Smaller than this its words are not read: from there on it is moved sideways.
const LEAST: f32 = 0.72;

fn of(a: &mut Answer, at: usize) -> Option<&mut Diagram> { if let Some(super::blocks::Block::Diagram(d)) = a.blocks.get_mut(at) { Some(d) } else { None } }
pub fn turn(a: &mut Answer, at: usize, cx: &mut Context<Answer>) { if let Some(d) = of(a, at) { d.coded = !d.coded; cx.notify(); } }

pub fn card(at: usize, d: &mut Diagram, copied: bool, answer: &str, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let group = SharedString::from(format!("diagram{at}"));
    let made = d.made.clone();
    let measure = { let (place, me) = (d.wide.clone(), cx.entity()); canvas(move |b, window, cx| {
        let w = f32::from(b.size.width);
        if (place.get() - w).abs() > 0.5 { place.set(w); window.defer(cx, move |_, cx| me.update(cx, |_, cx| cx.notify())); }
    }, |_, _, _, _| {}).w_full().h(px(0.0)) };
    let room = if d.wide.get() > 0.0 { d.wide.get() } else { 520.0 };
    let k = (room / made.width).clamp(LEAST, 1.0);
    let (w, h) = (made.width * k, made.height * k);
    let body = if d.coded { super::code::block(at, &d.code, copied, answer, cx) } else {
        let art = made.clone();
        div().id(("diagram-room", at)).w_full().overflow_x_scroll().track_scroll(&d.scroll)
            .child(div().w(px(w.max(room))).flex().justify_center().child(canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, window, cx| {
                paint(&mut Sheet::Window(window, cx), &art, (b.origin.x.into(), b.origin.y.into()), k, l);
            }).w(px(w)).h(px(h)))).into_any_element()
    };
    let text: String = d.code.text.to_string();
    let mut buttons = vec![table::small(("diagram-code", at), if d.coded { "workflow" } else { "code" }, if d.coded { t!("Ver el diagrama") } else { t!("Ver el código") }, cx).on_click(cx.listener(move |a, _, _, cx| turn(a, at, cx))).into_any_element()];
    if !d.coded {
        buttons.push(table::small(("diagram-save", at), "save", t!("Guardar como imagen"), cx).on_click(cx.listener(move |a, _, _, cx| chart::keep(a, at, cx))).into_any_element());
        buttons.push(table::small(("diagram-copy", at), if copied { "check" } else { "copy" }, t!("Copiar como imagen"), cx).on_click(cx.listener(move |a, _, _, cx| chart::take(a, at, cx))).into_any_element());
    }
    let title = made.title.clone().map(|t| div().pb(px(6.0)).text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).child(t));
    let said = made.nodes.iter().map(|n| n.lines.join(" ")).collect::<Vec<_>>().join(", ");
    let shape = div().id(("diagram", at)).w_full().flex().flex_col().px(px(12.0)).py(px(12.0)).rounded(px(12.0)).bg(l.ink.opacity(0.03)).border_1().border_color(l.ink.opacity(0.11)).aria_label(tf!("Diagrama: {}", said)).children(title).child(measure).child(body);
    let (coded, me) = (d.coded, cx.entity());
    div().relative().w_full().group(group.clone()).child(shape)
        // Over the code it rides the edge: the code has its own button there.
        .child(div().absolute().top(px(if d.coded { -20.0 } else { 0.0 })).right_0().size_0().child(table::corners(group, copied || d.coded, buttons)))
        .context_menu(move |menu, _, _| {
            let (a, b, c, text) = (me.clone(), me.clone(), me.clone(), text.clone());
            menu.item(PopupMenuItem::new(if coded { t!("Ver el diagrama") } else { t!("Ver el código") }).on_click(move |_, _, cx| a.update(cx, |a, cx| turn(a, at, cx))))
                .item(PopupMenuItem::new(t!("Copiar el código")).on_click(move |_, _, cx| crate::shortcuts::copy(text.clone(), cx)))
                .item(PopupMenuItem::new(t!("Copiar como imagen")).on_click(move |_, _, cx| b.update(cx, |a, cx| chart::take(a, at, cx))))
                .item(PopupMenuItem::new(t!("Guardar como imagen…")).on_click(move |_, _, cx| c.update(cx, |a, cx| chart::keep(a, at, cx))))
        }).into_any_element()
}
/// The page that is saved: all of it at its size.
pub fn page(d: &Drawing, l: Look) -> (Page, f32, f32) {
    let mut page = Page::default();
    let top = if d.title.is_some() { 48.0 } else { 24.0 };
    let sheet = &mut Sheet::Page(&mut page);
    if let Some(t) = &d.title { sheet.write(t, (24.0, 18.0), 0.0, 15.0, FontWeight::SEMIBOLD, l.ink); }
    paint(sheet, d, (24.0, top), 1.0, l);
    (page, d.width + 48.0, d.height + top + 24.0)
}

/// The ground of a box, whole, so that no line shows through it.
fn over(paper: Hsla, ink: Hsla, much: f32) -> Hsla { let (p, i) = (Rgba::from(paper), Rgba::from(ink)); let mix = |a: f32, b: f32| a + (b - a) * much; Rgba { r: mix(p.r, i.r), g: mix(p.g, i.g), b: mix(p.b, i.b), a: 1.0 }.into() }
fn paint(sheet: &mut Sheet, d: &Drawing, from: (f32, f32), k: f32, l: Look) {
    let at = |x: f32, y: f32| (from.0 + x * k, from.1 + y * k);
    let area = |x: f32, y: f32, w: f32, h: f32| { let p = at(x, y); Bounds::new(point(px(p.0), px(p.1)), size(px(w * k), px(h * k))) };
    let ground = over(l.paper, l.ink, 0.03);
    for g in &d.groups {
        sheet.slab(area(g.x, g.y, g.w, g.h), [8.0 * k; 4], l.ink.opacity(0.035), Some((1.0, l.ink.opacity(0.16))));
        sheet.write(&g.title, at(g.x + 10.0, g.y + 5.0), 0.0, SMALL * k, FontWeight::MEDIUM, l.soft);
    }
    let line = l.ink.opacity(0.55);
    for e in &d.edges {
        let points: Vec<(f32, f32)> = e.points.iter().map(|p| at(p.0, p.1)).collect();
        let (Some(&first), Some(&last)) = (points.first(), points.last()) else { continue };
        let mut path = Path::default();
        path.go(first);
        // With straight arrivals: it leaves and comes in along the way of the diagram.
        if e.curved { path.arc_through(&points); } else { path.follow(&points, "linear"); }
        sheet.stroke(&path, if e.thick { 2.4 } else { 1.3 } * k.max(0.8), if e.dashed && e.end == Tip::None && e.label.is_empty() { l.ink.opacity(0.22) } else { line }, e.dashed.then_some(4.0 * k));
        let ways = if e.curved { path.ends() } else { (points.len() > 1).then(|| (points[1], points[points.len() - 2])) };
        let Some((next, before)) = ways else { continue };
        tip(sheet, e.end, before, last, k, l);
        tip(sheet, e.start, next, first, k, l);
    }
    for n in &d.nodes {
        let (x, y, w, h) = (n.x, n.y, n.w, n.h);
        let (fill, edge) = (over(l.paper, l.ink, if n.shape == Shape::Note { 0.12 } else { 0.07 }), l.ink.opacity(if n.shape == Shape::Note { 0.0 } else { 0.38 }));
        let poly = |sheet: &mut Sheet, all: &[(f32, f32)]| { let mut p = Path::default(); for (i, c) in all.iter().enumerate() { let c = at(c.0, c.1); if i == 0 { p.go(c); } else { p.line(c); } } p.close(); sheet.fill(&p, fill, fill); sheet.stroke(&p, 1.0, edge, None); };
        match n.shape {
            Shape::Diamond => poly(sheet, &[(x + w / 2.0, y), (x + w, y + h / 2.0), (x + w / 2.0, y + h), (x, y + h / 2.0)]),
            Shape::Hexagon => poly(sheet, &[(x + 14.0, y), (x + w - 14.0, y), (x + w, y + h / 2.0), (x + w - 14.0, y + h), (x + 14.0, y + h), (x, y + h / 2.0)]),
            Shape::Slant => poly(sheet, &[(x + 14.0, y), (x + w, y), (x + w - 14.0, y + h), (x, y + h)]),
            Shape::Store => {
                // A drum: its lid is seen from above.
                let e = 7.0;
                let mut p = Path::default();
                p.go(at(x, y + e)).bend(at(x + w / 2.0, y), at(x + w * 0.1, y)).bend(at(x + w, y + e), at(x + w * 0.9, y)).line(at(x + w, y + h - e)).bend(at(x + w / 2.0, y + h), at(x + w * 0.9, y + h)).bend(at(x, y + h - e), at(x + w * 0.1, y + h)).close();
                sheet.fill(&p, fill, fill);
                sheet.stroke(&p, 1.0, edge, None);
                let mut lid = Path::default();
                lid.go(at(x, y + e)).bend(at(x + w / 2.0, y + e * 2.0), at(x + w * 0.1, y + e * 2.0)).bend(at(x + w, y + e), at(x + w * 0.9, y + e * 2.0));
                sheet.stroke(&lid, 1.0, edge, None);
            }
            s => { let r = match s { Shape::Pill | Shape::Circle => h / 2.0, Shape::Round => 12.0, Shape::Note => 4.0, _ => 7.0 }; sheet.slab(area(x, y, w, h), [r * k; 4], fill, (n.shape != Shape::Note).then_some((1.0, edge))); }
        }
        let (letter, step) = if n.shape == Shape::Note { (SMALL, 14.0) } else { (LETTER, LINE) };
        let top = y + (h - n.lines.len() as f32 * step) / 2.0 + if n.shape == Shape::Store { 4.0 } else { 0.0 };
        for (i, t) in n.lines.iter().enumerate() { sheet.write(t, at(x + w / 2.0, top + i as f32 * step), 0.5, letter * k, if n.shape == Shape::Note { FontWeight::NORMAL } else { FontWeight::MEDIUM }, l.ink); }
    }
    // Last, so that no line crosses the words of another.
    for e in d.edges.iter().filter(|e| !e.label.is_empty()) {
        let (w, h) = (e.label.iter().map(|t| bruh_diagram::wide(t, SMALL)).fold(0.0, f32::max) + 6.0, e.label.len() as f32 * 14.0);
        if e.curved { sheet.slab(area(e.at.0 - w / 2.0, e.at.1 - h / 2.0, w, h), [3.0; 4], ground, None); }
        for (i, t) in e.label.iter().enumerate() { sheet.write(t, at(e.at.0, e.at.1 - h / 2.0 + i as f32 * 14.0), 0.5, SMALL * k, FontWeight::NORMAL, l.soft); }
    }
}
/// The end of a line, looking where it goes.
fn tip(sheet: &mut Sheet, kind: Tip, from: (f32, f32), to: (f32, f32), k: f32, l: Look) {
    let ink = l.ink.opacity(0.75);
    let long = (to.0 - from.0).hypot(to.1 - from.1);
    if kind == Tip::None || long < 0.01 { return; }
    let (x, y) = ((to.0 - from.0) / long, (to.1 - from.1) / long);
    let at = |back: f32, side: f32| (to.0 - (x * back + y * side) * k, to.1 - (y * back - x * side) * k);
    let mut p = Path::default();
    match kind {
        Tip::Arrow => { p.go(to).line(at(8.0, 4.0)).line(at(8.0, -4.0)).close(); let ink = over(l.paper, l.ink, 0.75); sheet.fill(&p, ink, ink); }
        Tip::Open => { p.go(at(8.0, 4.5)).line(to).line(at(8.0, -4.5)); sheet.stroke(&p, 1.3, ink, None); }
        Tip::Cross => { p.go(at(10.0, 4.0)).line(at(2.0, -4.0)).go(at(10.0, -4.0)).line(at(2.0, 4.0)); sheet.stroke(&p, 1.5, ink, None); }
        Tip::Dot => sheet.disc(at(4.0, 0.0), 4.0 * k, over(l.paper, l.ink, 0.75), None),
        Tip::None => {}
    }
}
