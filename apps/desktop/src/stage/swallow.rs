//! The big window goes into him for a live conversation. A picture of it takes its place on the screen, the window is put away
//! behind it, and he swallows the picture on his way up (`float::gulp`). It is not closing it: it comes back as it was.
use super::*;
use crate::look::Look;
use futures::channel::oneshot;

/// The corners of a window of the system, in points.
const ROUND: f32 = 16.0;

/// Whether there is a big window for him to swallow, with him on its edge.
pub fn can(room: &Room, cx: &App) -> bool { let s = &room.parts.stage; s.shape == Shape::Room && !s.moving && s.native.is_some() && float::visible(room, cx) }

/// `then` is once the window is away and he has let go of its edge, with who has the front since then: until it changes, the user
/// is still where they were.
pub fn swallow(room: &mut Room, window: &mut Window, cx: &mut Context<Room>, then: impl FnOnce(&mut Room, i32, &mut Window, &mut Context<Room>) + 'static) {
    if !can(room, cx) { return; }
    if room.dictated.is_some() { room.dictate(cx); }
    let paper = { let p = Rgba::from(Look::of(cx).paper); [p.r, p.g, p.b].map(|c| (c * 255.0).round() as u8) };
    let s = &mut room.parts.stage;
    let Some(n) = s.native else { return };
    let from = native::now(n);
    s.kept = Some(from);
    s.trip += 1;
    s.moving = true;
    keep(s, cx);
    let (round, still) = (s.trip, cx.reduce_motion());
    let head = float::head(room, cx).map_or(from.mid(), |h| h.at);
    let (send, picture) = oneshot::channel();
    if !still { native::picture(n, move |p| { let _ = send.send(p); }); window.refresh(); }
    cx.notify();
    cx.spawn_in(window, async move |this, cx| {
        // A script never shows the window, so nothing draws it by itself.
        #[cfg(feature = "puppet")]
        if this.read_with(cx, |room, _| room.parts.stage.quiet && !still).unwrap_or(false) { let _ = cx.update(|window, cx| { window.refresh(); window.draw(cx).clear(cx); if let Ok(p) = window.render_to_image() { native::hand(n, p) } }); }
        let late = cx.background_executor().timer(float::PATIENCE);
        let picture = if still { None } else { futures::select_biased! { p = futures::FutureExt::fuse(picture) => p.ok(), _ = futures::FutureExt::fuse(late) => None } };
        if let Some(picture) = picture {
            let made = cx.background_executor().spawn(async move { let scale = picture.width() as f32 / from.w.max(1.0); std::sync::Arc::new(float::dressed(picture, ROUND * scale, paper)) }).await;
            let _ = this.update(cx, |room, cx| if room.parts.stage.trip == round { float::gulp(room, made, from, cx) });
            for _ in 0..40 {
                cx.background_executor().timer(Duration::from_millis(8)).await;
                if this.read_with(cx, |room, cx| float::gulp_ready(room, cx)).unwrap_or(true) { break; }
            }
            // Drawn before the window goes, so nothing blinks.
            cx.background_executor().timer(Duration::from_millis(34)).await;
        } else if !still {
            // Without a picture it is the window itself that closes over him.
            let _ = this.update(cx, |room, _| room.parts.stage.lay = Some(size(px(from.w / crate::zoom::now()), px(from.h / crate::zoom::now()))));
            native::least(n, 1.0, 1.0);
            let to = Rect { x: head.0 - 20.0, y: head.1 - 15.0, w: 40.0, h: 30.0 };
            run(cx, TRIP * 1.5, |t, cx| { let here = this.read_with(cx, |room, _| room.parts.stage.trip == round).unwrap_or(false); if here { native::frame(n, from.toward(to, t * t)); native::fade(n, 1.0 - t * t); } here }).await;
        }
        if !this.read_with(cx, |room, _| room.parts.stage.trip == round).unwrap_or(false) { return; }
        // He lets go first: tied to it, the system would hide him too.
        let _ = this.update(cx, |room, cx| float::gulp_go(room, cx));
        cx.background_executor().timer(Duration::from_millis(16)).await;
        native::out(n);
        native::fade(n, 1.0);
        let gone = native::leave();
        let ahead = native::ahead();
        let _ = this.back_in(cx, |room, window, cx| {
            let s = &mut room.parts.stage;
            (s.shape, s.moving, s.lay, s.glow) = (Shape::Away, false, None, 1.0);
            then(room, ahead, window, cx);
            cx.notify();
        });
        rest(&this, gone, cx).await;
    }).detach();
}
/// The one the user has in front, to compare with what `swallow` gave. Bruh itself does not count as going elsewhere.
pub fn elsewhere(then: i32) -> bool { let now = native::ahead(); now != then && now != std::process::id() as i32 }
