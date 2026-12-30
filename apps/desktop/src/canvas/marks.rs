//! The versions of the canvas, at its top: one for each turn that changed it, to go back to any.
use super::{view::paint, *};
use crate::{look::*, room::Room, speech::Edge, typing::menu::Entry};
use bruh_core::board::marks;

/// Keeps what there is as a version, off the thread of the window. Nothing when nothing changed.
pub(super) fn cut(room: &mut Room, said: String, cx: &mut Context<Room>) {
    let Some(s) = room.parts.canvas.studio.as_ref().filter(|s| s.ready) else { return };
    let (home, board) = (s.home.clone(), s.board.clone());
    cx.spawn(async move |this, cx| {
        let id = board.id.clone();
        let done = cx.background_executor().spawn({ let home = home.clone(); async move { marks::cut(&home, &board, &said) } }).await;
        within(&this, cx, &id, |room, cx| {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            match done { Ok(Some(mark)) => s.adjust(|b| marks::add(&home, b, mark)), Ok(None) => return, Err(why) => s.notice = tf!("No se pudo guardar la versión: {why}", why = why) }
            cx.notify();
        });
    }).detach();
}
/// The turn is over and nothing is being made any more: that is its version.
pub(super) fn settle(room: &mut Room, cx: &mut Context<Room>) {
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if s.drawing || s.works.values().any(|w| !w.bad) { return; }
    if let Some(said) = s.due.take() { cut(room, said, cx); }
}
fn go(room: &mut Room, n: u32, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.canvas.studio else { return };
    let (home, board) = (s.home.clone(), s.board.clone());
    cx.spawn(async move |this, cx| {
        let id = board.id.clone();
        let found = cx.background_executor().spawn(async move { marks::back(&home, &board, n) }).await;
        within(&this, cx, &id, |room, cx| {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            match found {
                Some(old) => { s.edit(&tf!("Volver al lienzo v{n}", n = n), |b| { let marks = std::mem::take(&mut b.marks); *b = old; b.marks = marks; b.mark = Some(n); }); s.aim = Some(studio::Aim::Fit(false)); }
                None => s.notice = t!("Esa versión ya no está").into(),
            }
            cx.notify();
        });
    }).detach();
}

fn entries(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let does = |title: String, run: Box<dyn Fn(&mut Room, &mut Context<Room>)>| { let me = me.clone(); Entry::row(title, move |_, cx| { let _ = me.update(cx, |room, cx| { run(room, cx); cx.notify(); }); }) };
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let (now, clock) = (s.board.mark, bruh_core::model::now());
    let mut all = vec![Entry::header(t!("Versiones del lienzo"))];
    for m in s.board.marks.iter().rev().take(14) {
        let n = m.n;
        let said: String = if m.said.chars().count() > 44 { m.said.chars().take(44).collect::<String>() + "…" } else { m.said.clone() };
        all.push(does(format!("v{n}  ·  {said}"), Box::new(move |room, cx| go(room, n, cx))).on(Some(n) == now).note(crate::sides::list::ago(m.date, clock)));
    }
    if !s.board.marks.is_empty() { all.push(Entry::line()); }
    all.push(does(t!("Guardar esta versión").into(), Box::new(|room, cx| cut(room, t!("Guardada a mano").into(), cx))).sf("plus", "plus").enabled(!s.board.pieces.is_empty()));
    let steps = super::menus::history(room, cx);
    all.push(Entry::more(t!("Historial de cambios"), steps).sf("arrow.counterclockwise", "rotate-ccw-clock"));
    all
}
/// The version in front, which opens the list.
pub(super) fn button(room: &mut Room, short: bool, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = room.parts.canvas.studio.as_ref()?;
    if s.board.pieces.is_empty() && s.board.marks.is_empty() { return None; }
    let (p, me) = (paint(cx), cx.entity().downgrade());
    let words = match s.board.mark { Some(n) => format!("v{n}"), None if short => String::new(), None => t!("Versiones").into() };
    let face = div().h(px(26.0)).px(px(9.0)).flex().items_center().gap(px(5.0)).text_size(px(12.0)).font_weight(FontWeight::MEDIUM).whitespace_nowrap().text_color(p.primary)
        .child(glyph("rotate-ccw-clock", 14.0, p.primary)).when(!words.is_empty(), |d| d.child(words)).child(glyph("chevron.down", 10.0, p.soft).bold(true));
    Some(super::view::menu_button("canvas-marks", t!("Versiones del lienzo"), Edge::Trailing, true, cx, move |_, cx| me.update(cx, |room, cx| entries(room, cx)).unwrap_or_default(), face).into_any_element())
}
#[cfg(feature = "puppet")]
pub(super) fn named(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> { entries(room, cx) }
