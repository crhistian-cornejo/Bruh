//! Behind the head of the inbox, a strip of the engraved land.
use crate::{landscape::Band, room::Room};
use gpui::{prelude::*, *};
use std::{sync::Arc, time::Duration};

#[derive(Default)]
pub struct Pictures {
    band: Option<(Band, Arc<RenderImage>)>,
    making: Option<(Band, Task<()>)>,
    gone: Option<Arc<RenderImage>>,
}

/// The strip of land behind the head, printed away from the thread that draws. While a new one is made the one there was stays,
/// and a window being resized asks once it rests: a task replaced is a task dropped.
pub fn band(kept: &mut Pictures, wanted: Band, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if let Some(old) = kept.gone.take() { let _ = window.drop_image(old); }
    let have = kept.band.as_ref().is_some_and(|b| b.0 == wanted);
    if have { kept.making = None; } else if kept.making.as_ref().is_none_or(|m| m.0 != wanted) {
        let (spec, rest) = (wanted.clone(), kept.band.is_some());
        let task = cx.spawn(async move |room, cx| {
            if rest { cx.background_executor().timer(Duration::from_millis(120)).await; }
            let drawn = spec.clone();
            let image = cx.background_spawn(async move { drawn.print() }).await;
            let _ = room.update(cx, |room, cx| {
                let pictures = &mut room.parts.inbox.view.pictures;
                pictures.gone = pictures.band.replace((spec, image)).map(|b| b.1);
                pictures.making = None;
                cx.notify();
            });
        });
        kept.making = Some((wanted, task));
    }
    let (spec, image) = kept.band.as_ref()?;
    let (image, wide, tall) = (image.clone(), spec.wide as f32, spec.tall as f32);
    let picture = div().w(px(wide)).h(px(tall)).child(canvas(|_, _, _| {}, move |b, _, window, _| { let _ = window.paint_image(b, b, Corners::default(), image.clone(), 0, false); }).size_full());
    let strip = div().absolute().top_0().left_0().right_0().h(px(tall)).overflow_hidden().child(picture);
    // It comes in with the page; for who asked for less motion it is just there.
    Some(if cx.reduce_motion() { strip.into_any_element() } else { strip.with_animation("bandeja-franja", Animation::new(Duration::from_millis(280)).with_easing(crate::feel::ease_out), |d, t| d.opacity(t)).into_any_element() })
}
