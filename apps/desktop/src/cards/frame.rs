//! What the blocks of the generated interface share: their card, the head, the small buttons, the stars, the hole while one is
//! written and the photos from the internet.
use crate::{feel::{curve, tap, tint}, look::*};
use crate::speech::tip::Named as _;
use bruh_system::net::{Ask, Internet, Net};
use gpui::{prelude::*, *};
use std::{collections::{HashMap, VecDeque}, sync::Arc, time::Instant};

/// Figures that line up.
pub fn tabular() -> FontFeatures { FontFeatures(Arc::new(vec![("tnum".into(), 1)])) }
/// The card of the family of `chart`.
pub fn shell(l: Look) -> Div { div().relative().w_full().flex().flex_col().gap(px(8.0)).p(px(8.0)).rounded(px(12.0)).bg(l.ink.opacity(0.03)).border_1().border_color(l.ink.opacity(0.11)) }
/// The title and, at the right, how many there are.
pub fn head(title: Option<&str>, side: impl Into<SharedString>, l: Look) -> Option<Div> {
    let title = title?.to_owned();
    Some(div().flex().items_center().gap(px(8.0)).px(px(4.0)).pt(px(2.0))
        .child(div().flex_1().min_w_0().text_size(px(14.0)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(title))
        .child(div().flex_none().rounded(crate::look::corner::SMALL).bg(l.ink.opacity(0.055)).px(px(7.0)).py(px(2.0))
            .text_size(px(11.0)).line_height(px(14.0)).text_color(l.soft).font_features(tabular()).child(side.into())))
}
/// «★ 4,7 (2.100)». Without a rating there are no stars.
pub fn rating(value: Option<f64>, reviews: Option<u64>, l: Look) -> Option<Div> {
    let value = rating_text(value?, bruh_lang::now());
    Some(div().flex().flex_none().items_center().gap(px(3.0)).font_features(tabular())
        .child(glyph("star.fill", 12.0, l.wait))
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(l.ink).child(value))
        .children(reviews.map(|n| div().child(format!("({})", super::spec::number(n as f64, 0))))))
}
fn rating_text(value: f64, language: bruh_lang::Lang) -> String {
    let text = format!("{value:.1}");
    if language == bruh_lang::Lang::Es { text.replace('.', ",") } else { text }
}
/// A small button with a symbol and words, that opens something. The press does not reach the row under it.
pub fn action(id: impl Into<ElementId>, symbol: &'static str, words: &'static str, cx: &App, go: impl Fn(&mut Window, &mut App) + 'static) -> crate::feel::Tap {
    let l = Look::of(cx);
    tap(id, move |p, _, _| {
        div().h(px(22.0 * p.scale)).px(px(8.0 * p.scale)).flex().items_center().gap(px(4.0)).rounded(crate::look::corner::BUTTON).border_1().border_color(l.ink.opacity(0.13)).bg(l.ink.opacity(0.07 * p.light))
            .text_size(px(11.0 * p.scale)).font_weight(FontWeight::MEDIUM).text_color(tint(l.soft, l.ink, p.light))
            .child(glyph(symbol, 12.0 * p.scale, tint(l.soft, l.ink, p.light))).child(words)
    }).h(px(22.0)).aria_label(words).on_click(move |_, window, cx| { cx.stop_propagation(); go(window, cx) })
}
/// Its entrance, once: how far it got, from 0 to 1. Who asked for less motion sees it whole.
pub fn arrive(since: &mut Option<Instant>, window: &mut Window, cx: &App) -> f32 {
    let seconds = super::since(since, cx);
    if seconds < 0.3 && super::frozen(cx).is_none() { window.request_animation_frame(); }
    curve(0.2, 0.9, 0.3, 1.0)(seconds / 0.3)
}
/// While the block is still being written: a hole the size of what comes.
pub fn waiting(language: &str, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    let (words, high, icon) = match language {
        "places" => (t!("Dibujando el mapa…"), 180.0, "map-pin"),
        "cards" => (t!("Preparando las fichas…"), 120.0, "columns-3"),
        "timeline" => (t!("Ordenando el itinerario…"), 90.0, "calendar-clock"),
        "ask" => (t!("Preparando la pregunta…"), 90.0, "list-checks"),
        "weather" => (t!("Preparando el clima…"), 104.0, "cloud"),
        "math" | "latex" | "tex" | "katex" => (t!("Escribiendo la fórmula…"), 44.0, "code"),
        _ => (t!("Dibujando la gráfica…"), 64.0, "chart-column"),
    };
    shell(l).min_h(px(high)).items_center().justify_center()
        .when(high >= 80.0, |d| d.child(div().size(px(32.0)).rounded(px(10.0)).bg(l.hue.opacity(0.10))
            .flex().items_center().justify_center().child(glyph(icon, 18.0, l.hue))))
        .child(div().flex().items_center().gap(px(7.0)).max_w_full()
            .child(dot(SharedString::from(format!("wait-{language}")), l.hue, true, cx))
            .child(div().min_w_0().text_size(px(12.0)).text_color(l.soft).child(words))).into_any_element()
}

/// The photos asked for, by address. `None` while one comes or if it never did.
#[derive(Default)]
struct Photos { /// The sites whose photos the user asked to see, until Bruh closes.
    allowed: std::collections::HashSet<String>, made: HashMap<String, Option<Arc<RenderImage>>>, order: VecDeque<String> }
impl Global for Photos {}
/// Big homes of public photos: what is asked of them is not seen by who wrote the address.
const KNOWN: [&str; 9] = ["upload.wikimedia.org", "images.unsplash.com", "i.scdn.co", "mzstatic.com", "i.ytimg.com", "googleusercontent.com", "media-cdn.tripadvisor.com", "m.media-amazon.com", "cdn.shopify.com"];
fn host(url: &str) -> Option<String> { let rest = url.strip_prefix("https://")?; let host = rest.split(['/', '?', '#']).next()?; (!host.is_empty() && !host.contains('@')).then(|| host.to_lowercase()) }
/// An address may carry out what the conversation knows, so a photo of any other site waits for a touch of the user.
fn free(url: &str, cx: &mut App) -> bool {
    let Some(host) = host(url) else { return false };
    KNOWN.iter().any(|k| host.strip_suffix(k).is_some_and(|r| r.is_empty() || r.ends_with('.'))) || cx.default_global::<Photos>().allowed.contains(&host)
}
/// Only https, at most 6 MB, 12 seconds and a sensible size: what a model names is not trusted.
pub fn photo(url: &str, cx: &mut App) -> Option<Arc<RenderImage>> {
    if let Some(known) = cx.default_global::<Photos>().made.get(url) { return known.clone(); }
    let photos = cx.default_global::<Photos>();
    photos.made.insert(url.into(), None);
    photos.order.push_back(url.into());
    // Only the latest ones are kept.
    let old = (photos.order.len() > 80).then(|| photos.order.pop_front()).flatten().and_then(|u| photos.made.remove(&u).flatten());
    if let Some(old) = old { cx.drop_image(old, None); }
    let address = url.to_owned();
    cx.spawn(async move |cx| {
        let from = address.clone();
        let made = cx.background_executor().spawn(async move { Internet.ask(Ask::get(from, 12.0).most(6_000_000).head("User-Agent", "Bruh/1")).ok().filter(|r| r.status == 200).and_then(|r| decode(&r.body, 480)) }).await;
        cx.update(|cx| if let (Some(made), Some(slot)) = (made, cx.default_global::<Photos>().made.get_mut(&address)) { *slot = Some(made); cx.refresh_windows(); });
    }).detach();
    None
}
/// A picture ready for the screen, no longer on its long side than `most` pixels.
pub fn decode(bytes: &[u8], most: u32) -> Option<Arc<RenderImage>> {
    let (w, h) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?.into_dimensions().ok()?;
    if w == 0 || h == 0 || w > 8000 || h > 8000 { return None; }
    let picture = image::load_from_memory(bytes).ok()?;
    let picture = if w.max(h) > most { picture.resize(most, most, image::imageops::FilterType::Triangle) } else { picture };
    let mut rgba = picture.into_rgba8();
    for p in rgba.chunks_exact_mut(4) { p.swap(0, 2); }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(rgba)])))
}
/// The box of a photo: its place is taken from the start, so nothing moves when it arrives.
pub fn thumb(url: &str, wide: f32, high: f32, radius: f32, fallback: &'static str, cx: &mut App) -> Div {
    let l = Look::of(cx);
    let base = div().relative().flex_none().w(px(wide)).h(px(high)).rounded(px(radius)).bg(l.ink.opacity(0.06)).flex().items_center().justify_center();
    if !free(url, cx) {
        let Some(site) = host(url) else { return base.child(glyph(fallback, 18.0, l.faint)) };
        let said = SharedString::from(tf!("Cargar las fotos de {site}", site = site));
        return base.child(tap(SharedString::from(format!("photo-{url}")), move |p, _, _| div().size_full().flex().items_center().justify_center().bg(l.ink.opacity(0.08 * p.light)).child(glyph("image", 18.0, l.soft)))
            .absolute().inset_0().says(said.clone(), "").aria_label(said).on_click(move |_, _, cx| { cx.stop_propagation(); cx.default_global::<Photos>().allowed.insert(site.clone()); cx.refresh_windows(); }));
    }
    match photo(url, cx) {
        Some(picture) => base.child(img(picture).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).rounded(px(radius))),
        None => base.child(glyph(fallback, 18.0, l.faint)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn stars_use_the_language_of_the_card() {
        use bruh_lang::Lang;
        assert_eq!(super::rating_text(4.7, Lang::En), "4.7");
        assert_eq!(super::rating_text(4.7, Lang::Es), "4,7");
        assert_eq!(super::rating_text(5.0, Lang::Zh), "5.0");
    }
    #[test]
    fn a_photo_says_its_site() {
        assert_eq!(super::host("https://Example.com/a.png?x=1").as_deref(), Some("example.com"));
        assert_eq!((super::host("http://a.com/x"), super::host("https://a.com@b.com/x"), super::host("https://?x")), (None, None, None));
    }
}
