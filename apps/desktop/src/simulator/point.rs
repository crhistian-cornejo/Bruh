//! The user points at something of the phone to talk about it. The screen is held still as a picture, what is under the pointer is
//! marked, and a click takes it to the chat: what it is, where, and how it looks.
use super::{Family, hands};
use crate::{look::*, room::Room};
use bruh_core::phone::Screen;
use gpui::{prelude::*, *};
use std::sync::Arc;

pub struct State { pub family: Family, picture: Arc<RenderImage>, bytes: Vec<u8>, size: (u32, u32), screen: Screen, hot: Option<usize>, room: Bounds<Pixels> }

/// Holds the screen still to point at it, or lets it go again.
pub fn flip(room: &mut Room, family: Family, cx: &mut Context<Room>) {
    if room.parts.simulator.point.take().is_some() { return; }
    hands::still(room, family, cx, move |room, got, _| match got {
        Ok((screen, bytes, size)) => {
            let Some(mut all) = image::load_from_memory(&bytes).ok().map(|i| i.into_rgba8()) else { return };
            for p in all.as_chunks_mut::<4>().0 { p.swap(0, 2); }
            room.parts.simulator.point = Some(State { family, picture: Arc::new(RenderImage::new(vec![image::Frame::new(all)])), bytes, size, screen, hot: None, room: Bounds::default() });
        }
        Err(why) => room.notice = Some(if why.is_empty() { t!("No se pudo capturar la pantalla").into() } else { why }),
    });
}
/// Where a picture goes whole in the room there is.
fn seat(room: Bounds<Pixels>, (w, h): (u32, u32)) -> Bounds<Pixels> {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let k = (f32::from(room.size.width) / w).min(f32::from(room.size.height) / h);
    Bounds::centered_at(room.center(), size(px(w * k), px(h * k)))
}
impl State {
    /// How much a unit of the screen measures in the window.
    fn scale(&self) -> f32 { f32::from(seat(self.room, self.size).size.width) / self.screen.size.0.max(1.0) as f32 }
    fn under(&self, p: Point<Pixels>) -> Option<usize> {
        let (at, k) = (seat(self.room, self.size), self.scale());
        if !at.contains(&p) || k <= 0.0 { return None; }
        self.screen.under((f32::from(p.x - at.origin.x) / k) as f64, (f32::from(p.y - at.origin.y) / k) as f64)
    }
}
/// What was pointed at goes to the field of the chat, with a picture of that part.
fn take(room: &mut Room, at: Option<usize>, window: &mut Window, cx: &mut Context<Room>) {
    let Some(s) = &room.parts.simulator.point else { return };
    let Some(node) = at.and_then(|i| s.screen.nodes.get(i)).cloned() else { return };
    let phone = match s.family { Family::Ios => "iPhone", Family::Droid => "Android" };
    let [x, y, w, h] = node.frame.map(|n| n.round());
    let named = if node.id.is_empty() { String::new() } else { format!(", id `{}`", node.id) };
    let add = tf!("En la pantalla del {phone} señalo este elemento: {element}{named} ({w} × {h} en {x}, {y}).", phone = phone, element = node.title(), named = named, w = w, h = h, x = x, y = y);
    let part = cut(&s.bytes, s.size, s.screen.size, node.frame);
    let old = room.fields.text.read(cx).value().to_string();
    room.fields.write(if old.is_empty() { format!("{add}\n") } else { format!("{old}\n\n{add}\n") }, window, cx);
    if let Some(part) = part {
        let folder = std::env::temp_dir().join(format!("bruh-senala-{}", bruh_core::model::id()));
        let file = folder.join("elemento.png");
        if std::fs::create_dir_all(&folder).is_ok() && part.save(&file).is_ok() { room.attach(std::slice::from_ref(&file), cx); }
        let _ = std::fs::remove_dir_all(&folder);
    }
    room.parts.simulator.point = None;
    cx.notify();
}
/// That element with a little of what is around it.
fn cut(bytes: &[u8], (pw, ph): (u32, u32), (sw, sh): (f64, f64), [x, y, w, h]: [f64; 4]) -> Option<image::DynamicImage> {
    let (kx, ky, air) = (pw as f64 / sw.max(1.0), ph as f64 / sh.max(1.0), 12.0);
    let (a, b) = (((x - air) * kx).clamp(0.0, pw as f64) as u32, ((y - air) * ky).clamp(0.0, ph as f64) as u32);
    let (c, d) = (((x + w + air) * kx).clamp(0.0, pw as f64) as u32, ((y + h + air) * ky).clamp(0.0, ph as f64) as u32);
    (c > a + 2 && d > b + 2).then(|| image::load_from_memory(bytes).ok().map(|i| i.crop_imm(a, b, c - a, d - b))).flatten()
}
pub fn view(room: &Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let s = room.parts.simulator.point.as_ref()?;
    let (l, tint) = (Look::of(cx), gpui_component::Theme::global(cx).primary);
    let (at, k, origin) = (seat(s.room, s.size), s.scale(), s.room.origin);
    let place = |[x, y, w, h]: [f64; 4]| div().absolute().left(at.origin.x - origin.x + px(x as f32 * k)).top(at.origin.y - origin.y + px(y as f32 * k)).w(px(w as f32 * k)).h(px(h as f32 * k));
    let hot: Vec<Div> = s.hot.and_then(|i| s.screen.nodes.get(i)).map(|n| {
        let mark = place(n.frame).rounded(px(5.0)).border_2().border_color(tint).bg(tint.opacity(0.12));
        // The name has a place of its own, as wide as it needs: under it, over it when it is at the foot, and never out at the right.
        const WIDE: f32 = 200.0;
        let [x, y, _, h] = n.frame.map(|v| v as f32 * k);
        let (whole, tall) = (f32::from(at.size.width), f32::from(at.size.height));
        let top = if y + h + 28.0 > tall { y - 25.0 } else { y + h + 4.0 };
        let name = div().absolute().left(at.origin.x - origin.x + px(x.min(whole - WIDE).max(0.0))).top(at.origin.y - origin.y + px(top.max(0.0))).w(px(WIDE)).flex()
            .child(div().max_w_full().px(px(7.0)).py(px(2.0)).rounded(px(6.0)).bg(l.ink).text_color(l.paper).text_size(px(11.0)).truncate().child(n.title()));
        vec![mark, name]
    }).unwrap_or_default();
    let me = cx.weak_entity();
    let measure = canvas(move |b, _, cx| { let _ = me.update(cx, |room, cx| if let Some(s) = &mut room.parts.simulator.point { if s.room != b { s.room = b; let me = cx.entity(); cx.defer(move |cx| me.update(cx, |_, cx| cx.notify())); } }); }, |_, _, _, _| {}).absolute().inset_0();
    let quiet = s.screen.nodes.is_empty();
    Some(div().id("sim-point").size_full().relative().cursor(CursorStyle::Crosshair).child(measure)
        .child(place([0.0, 0.0, s.screen.size.0, s.screen.size.1]).rounded(px(18.0)).overflow_hidden().border_1().border_color(l.ink.opacity(0.14)).child(img(ImageSource::Render(s.picture.clone())).size_full().rounded(px(18.0))))
        .children(hot)
        .when(quiet, |d| d.child(div().absolute().bottom(px(14.0)).left_0().right_0().flex().justify_center().child(div().px(px(10.0)).py(px(4.0)).rounded(px(8.0)).bg(l.ink).text_color(l.paper).text_size(px(11.5)).child(t!("Esta app no dice qué hay en su pantalla")))))
        .on_mouse_move(cx.listener(|room, e: &MouseMoveEvent, _, cx| if let Some(s) = &mut room.parts.simulator.point { let now = s.under(e.position); if s.hot != now { s.hot = now; cx.notify(); } }))
        .on_mouse_down(MouseButton::Left, cx.listener(|room, e: &MouseDownEvent, window, cx| { let at = room.parts.simulator.point.as_ref().and_then(|s| s.under(e.position)); take(room, at, window, cx); cx.stop_propagation(); }))
        .into_any_element())
}
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, more: &str, window: &mut Window, cx: &mut Context<Room>) {
    let at = more.trim_start_matches("take ").trim().parse::<usize>().ok().and_then(|n| n.checked_sub(1));
    if more.starts_with("take") { take(room, at, window, cx); } else if at.is_some() { if let Some(s) = &mut room.parts.simulator.point { s.hot = at; } } else { let which = room.parts.simulator.family(); flip(room, which, cx); }
}

#[cfg(test)]
mod tests {
    use super::{cut, seat};
    use gpui::{Bounds, point, px, size};
    #[test]
    fn the_picture_is_seen_whole_and_the_part_does_not_leave_it() {
        let at = seat(Bounds::new(point(px(10.0), px(0.0)), size(px(200.0), px(200.0))), (100, 400));
        assert_eq!((at.origin, at.size), (point(px(85.0), px(0.0)), size(px(50.0), px(200.0))));
        let mut bytes = std::io::Cursor::new(vec![]);
        image::DynamicImage::new_rgb8(100, 200).write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        let part = |f| cut(bytes.get_ref(), (100, 200), (50.0, 100.0), f).map(|i| (i.width(), i.height()));
        assert_eq!((part([20.0, 40.0, 10.0, 10.0]), part([45.0, 90.0, 50.0, 50.0]), part([400.0, 400.0, 5.0, 5.0])), (Some((68, 68)), Some((34, 44)), None));
    }
}
