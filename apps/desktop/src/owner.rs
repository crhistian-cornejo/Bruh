//! The user of this computer in what is drawn: read once, away from the thread that draws. The name and the picture do not leave it.
use crate::{hello::Hello, look::Look, room::Room};
use gpui::{prelude::*, *};
use std::sync::{Arc, OnceLock};

static WHO: OnceLock<(bruh_system::owner::Owner, Option<Arc<Image>>)> = OnceLock::new();

/// Reads the account behind and draws again when it is known.
pub fn load(cx: &mut Context<Room>) {
    if WHO.get().is_some() { return; }
    cx.spawn(async move |room, cx| {
        let who = cx.background_executor().spawn(async { read() }).await;
        let picture = who.picture.clone().map(|p| Arc::new(Image::from_bytes(ImageFormat::Png, p)));
        let _ = WHO.set((who, picture));
        let _ = room.update(cx, |_, cx| cx.notify());
    }).detach();
}
/// Photographs for the documents are not of whoever takes them: with the puppet, `BRUH_OWNER` is the name that is seen, without a picture.
fn read() -> bruh_system::owner::Owner {
    #[cfg(feature = "puppet")]
    if let Ok(name) = std::env::var("BRUH_OWNER") { return bruh_system::owner::Owner { name, picture: None }; }
    bruh_system::owner::Owner::read()
}
pub fn name() -> String { WHO.get().map(|w| w.0.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| t!("Tú").into()) }
/// Their picture in a circle, as the system shows it.
pub fn picture(size: f32, cx: &App) -> Option<Div> {
    let picture = WHO.get()?.1.clone()?;
    Some(div().relative().size(px(size)).flex_none().child(img(picture).size(px(size)).rounded_full().object_fit(ObjectFit::Cover))
        .child(div().absolute().inset_0().rounded_full().border(px(0.5)).border_color(Look::of(cx).ink.opacity(0.10))))
}
/// The same in the soft square of a button; with no picture, the first letter of their name.
pub fn portrait(size: f32, round: f32, cx: &App) -> Div {
    let l = Look::of(cx);
    let face = div().relative().size(px(size)).flex_none().rounded(px(round)).overflow_hidden();
    let edge = div().absolute().inset_0().rounded(px(round)).border(px(0.5)).border_color(l.ink.opacity(0.10));
    match WHO.get().and_then(|w| w.1.clone()) {
        Some(picture) => face.child(img(picture).size(px(size)).rounded(px(round)).object_fit(ObjectFit::Cover)).child(edge),
        None => face.bg(l.ink.opacity(0.10)).flex().items_center().justify_center().text_size(px(size * 0.46)).line_height(px(size * 0.6)).font_weight(FontWeight::SEMIBOLD).text_color(l.ink.opacity(0.8))
            .child(name().chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default()).child(edge),
    }
}
/// «Buenas noches, (picture) Name.» Without a name, what he always asks. Each word comes in on its own.
pub fn greeting(size: f32, hello: &Hello, cx: &App) -> Div {
    use chrono::Timelike;
    // Between words, what a space measures.
    let line = div().flex().flex_wrap().items_center().gap_x(px(size * 0.27)).text_size(px(size)).line_height(px(size * 1.3)).font_weight(FontWeight::MEDIUM);
    let first = WHO.get().map(|w| w.0.first().to_owned()).unwrap_or_default();
    if first.is_empty() { return line.children(t!("¿Qué hacemos?").split(' ').enumerate().map(|(n, w)| hello.word(n, div()).child(w))); }
    let hour = bruh_system::owner::greeting(chrono::Local::now().hour());
    let words = tf!("{hour},", hour = hour);
    let count = words.split(' ').count();
    // The picture and the name go together to the next line if they do not fit.
    line.children(words.split(' ').enumerate().map(|(n, w)| hello.word(n, div()).child(w.to_owned())))
        .child(div().min_w_0().flex().items_center().gap(px(size * 0.32)).children(picture(size * 1.22, cx).map(|p| hello.word(count, div().flex_none()).child(p))).child(hello.word(count + 1, div().min_w_0().truncate()).child(tf!("{first}.", first = first))))
}
