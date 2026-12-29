//! The menu Bruh draws (`FloatingMenu.swift`), for «Más acciones» and the right click on a message. It comes out of where it
//! was asked for, its rows one behind the other, and fades away. If the composer's menu lands, `Room::menu` can open that one.
use crate::{feel::{RowLight, ease_out, row, rows, smooth}, look::{Look, glyph, ground, shadow}, room::Room};
use gpui::{prelude::*, *};
use std::{rc::Rc, time::Instant};

pub type Run = Rc<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>;
#[derive(Clone)]
pub enum Entry { Row { icon: &'static str, title: SharedString, off: bool, run: Run }, Line, Emoji(String) }
impl Entry {
    pub fn row(icon: &'static str, title: impl Into<SharedString>, run: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> Entry { Entry::Row { icon, title: title.into(), off: false, run: Rc::new(run) } }
    pub fn enabled(mut self, on: bool) -> Entry { if let Entry::Row { off, .. } = &mut self { *off = !on; } self }
    fn tall(&self) -> f32 { match self { Entry::Line => 9.0, Entry::Emoji(_) => 36.0, Entry::Row { .. } => 28.0 } }
}
pub struct Open { at: Point<Pixels>, entries: Vec<Entry>, born: Instant, gone: Option<Instant>, light: Entity<RowLight> }

/// The card goes above the point when it fits, under it when not, and whole inside the window: its corner and whether it went up.
pub fn place(at: (f32, f32), card: (f32, f32), window: (f32, f32)) -> ((f32, f32), bool) {
    let (above, below) = (at.1 - 12.0 - 6.0 - 6.0, window.1 - at.1 - 12.0 - 6.0 - 6.0);
    let up = above >= card.1 || above > below;
    let x = (at.0 - 12.0).min(window.0 - 6.0 - card.0).max(6.0);
    let y = if up { at.1 - 12.0 - 6.0 - card.1 } else { at.1 + 12.0 + 6.0 };
    ((x, y.max(6.0)), up)
}

impl Room {
    pub(crate) fn menu(&mut self, at: Point<Pixels>, entries: Vec<Entry>, cx: &mut Context<Self>) {
        let light = cx.new(|_| RowLight::new(9.0));
        self.parts.speech.menu = Some(Open { at, entries, born: Instant::now(), gone: None, light });
        cx.notify();
    }
    pub(crate) fn close_menu(&mut self, cx: &mut Context<Self>) {
        if let Some(m) = &mut self.parts.speech.menu { m.gone.get_or_insert_with(Instant::now); cx.notify(); }
    }
}

pub fn card(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let open = room.parts.speech.menu.as_ref()?;
    let still = cx.reduce_motion();
    let leaving = open.gone.map(|g| if still { 1.0 } else { g.elapsed().as_secs_f32() / 0.2 });
    if leaving.is_some_and(|t| t >= 1.0) { room.parts.speech.menu = None; return None; }
    let (at, entries, born, light) = (open.at, open.entries.clone(), open.born, open.light.clone());
    let l = Look::of(cx);
    let font = window.text_style().font();
    let widest = entries.iter().filter_map(|e| match e { Entry::Row { title, .. } => Some(title.clone()), _ => None })
        .map(|t| { let run = TextRun { len: t.len(), font: font.clone(), color: l.ink, background_color: None, underline: None, strikethrough: None }; f32::from(window.text_system().shape_line(t, px(13.0), &[run], None).width) })
        .fold(0.0, f32::max);
    let wide = (widest.ceil() + 24.0 + 26.0 + 36.0).clamp(if entries.iter().any(|e| matches!(e, Entry::Emoji(_))) { 222.0 } else { 150.0 }, 440.0);
    let tall = entries.iter().map(Entry::tall).sum::<f32>() + 10.0;
    let screen = window.viewport_size();
    // Inside of the outline of the small chat, which is smaller than its window.
    let rim = crate::scenery::rim(cx);
    let ((x, y), up) = place((f32::from(at.x) - rim, f32::from(at.y) - rim), (wide, tall), (f32::from(screen.width) - 2.0 * rim, f32::from(screen.height) - 2.0 * rim));
    let (x, y) = (x + rim, y + rim);
    let t = born.elapsed().as_secs_f32();
    // The card settles with its spring and the rows arrive from the side of the button.
    let grow = if still { 1.0 } else { smooth(0.3).step(SpringState { position: 0.0, velocity: 0.0 }, 1.0, t).position.min(1.0) };
    let seen = leaving.map_or_else(|| ease_out((t / if still { 0.12 } else { 0.14 }).min(1.0)), |g| 1.0 - ease_out(g));
    if leaving.is_some() || (!still && t < 0.32) { window.request_animation_frame(); }
    let count = entries.len();
    let body = entries.into_iter().enumerate().map(|(i, e)| {
        let order = if up { count - 1 - i } else { i };
        let k = if still || leaving.is_some() { 1.0 } else { ease_out(((t - (order as f32 * 0.014).min(0.11)) / 0.18).clamp(0.0, 1.0)) };
        let shift = (1.0 - k) * if up { 9.0 } else { -9.0 };
        let inner = match e {
            Entry::Line => div().h(px(9.0)).flex().items_center().px(px(10.0)).child(div().w_full().h(px(1.0)).bg(l.ink.opacity(0.09))).into_any_element(),
            Entry::Emoji(item) => super::replies::row(room, &item, l.ink, cx).into_any_element(),
            Entry::Row { icon, title, off, run } => {
                let face = div().h(px(28.0)).px(px(7.0)).flex().items_center().gap(px(8.0)).text_size(px(13.0)).opacity(if off { 0.4 } else { 1.0 })
                    .child(div().size(px(18.0)).flex().items_center().justify_center().child(glyph(icon, 16.0, l.ink)))
                    .child(div().flex_1().min_w_0().truncate().child(title));
                // The air at the sides goes outside of the row, so that its light does not touch the edge of the card.
                if off { face.mx(px(5.0)).into_any_element() } else {
                    row(&light, SharedString::from(format!("menu {i}"))).mx(px(5.0)).child(face)
                        .on_click(cx.listener(move |room, _, window, cx| { room.close_menu(cx); run(room, window, cx); })).into_any_element()
                }
            }
        };
        div().relative().top(px(shift)).opacity(k).child(inner)
    }).collect::<Vec<_>>();
    let card = rows(&light, l.ink.opacity(0.10)).absolute().left(px(x)).top(px(y + (1.0 - grow) * if up { 6.0 } else { -6.0 })).w(px(wide)).py(px(5.0))
        .rounded(px(14.0)).bg(ground(&l)).border_1().border_color(l.ink.opacity(0.11)).shadow(vec![shadow(0.22, 12.0, 4.0)])
        .opacity(seen).occlude().children(body);
    let away = div().absolute().inset_0().when(leaving.is_none(), |d| d.occlude().on_any_mouse_down(cx.listener(|room, _, _, cx| room.close_menu(cx))));
    // Over everything and in the window's own coordinates, wherever the window hangs what goes over it.
    let all = div().relative().w(screen.width).h(screen.height).child(away).child(card);
    Some(deferred(anchored().position(point(px(0.0), px(0.0))).child(all)).with_priority(2).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::place;
    #[test]
    fn above_when_it_fits_and_inside_the_window() {
        assert_eq!(place((100.0, 600.0), (200.0, 150.0), (1000.0, 700.0)), ((88.0, 432.0), true));
        assert_eq!(place((990.0, 40.0), (200.0, 150.0), (1000.0, 700.0)), ((794.0, 58.0), false));
    }
}
