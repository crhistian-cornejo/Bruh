//! `cards`: results to compare at a glance, in a row that moves sideways. Pressing one opens its page, if it has one.
use super::{Answer, blocks::Block, frame};
use crate::{feel::tap, look::*};
use bruh_core::ui::{Card, Cards};
use gpui::{prelude::*, *};
use std::{rc::Rc, time::Instant};

const WIDE: f32 = 196.0;
const GAP: f32 = 8.0;

/// Blue, violet, coral and amber of Bruh: bright by night, deep enough by day to be read as small words.
const DARK: [u32; 4] = [0x7AAEFF, 0xA5A1FF, 0xFF918A, 0xF5B961];
const LIGHT: [u32; 4] = [0x2461BF, 0x5B47C7, 0xB93D38, 0x8A5600];
/// A point of the way from blue to amber, from 0 to 1.
pub fn along(at: f32, l: Look) -> Hsla {
    let all = if l.paper.l < 0.5 { DARK } else { LIGHT };
    let x = at.clamp(0.0, 1.0) * 3.0;
    let i = (x as usize).min(2);
    let (a, b, t) = (rgb(all[i]), rgb(all[i + 1]), x - i as f32);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    Rgba { r: mix(a.r, b.r), g: mix(a.g, b.g), b: mix(a.b, b.b), a: 1.0 }.into()
}

/// What any card of the row has, so the others leave its place and what is compared stays level.
#[derive(Clone, Copy, Default)]
struct Slots { picture: bool, badge: bool, long_title: bool, subtitle: bool, rating: bool, price: bool }
impl Slots {
    fn of(cards: &[Card]) -> Slots {
        let any = |f: fn(&Card) -> bool| cards.iter().any(f);
        Slots {
            picture: any(|c| c.image.is_some()), badge: any(|c| c.badge.is_some()), long_title: any(|c| c.title.chars().count() > 22),
            subtitle: any(|c| c.subtitle.is_some()), rating: any(|c| c.rating.is_some()), price: any(|c| c.price.is_some() || c.before.is_some()),
        }
    }
}
/// A fact too long for one line of the narrowest card goes under its name, in every card that has it.
fn stacked(cards: &[Card], name: &str) -> bool {
    cards.iter().flat_map(|c| &c.facts).any(|(k, v)| k == name && k.chars().count() + v.chars().count() > 26)
}

pub struct State { data: Rc<Cards>, since: Option<Instant>, scroll: ScrollHandle }
impl State { pub fn new(data: Cards) -> State { State { data: Rc::new(data), since: None, scroll: ScrollHandle::new() } } }

/// Where the row goes with an arrow: one screenful less one card, to the left edge of a card.
pub fn page(at: f32, step: i32, seen: f32, most: f32) -> f32 {
    let one = WIDE + GAP;
    let by = ((seen / one).floor() - 1.0).max(1.0) * one;
    (((at + step as f32 * by) / one).round() * one).clamp(0.0, most.max(0.0))
}

pub fn card(at: usize, state: &mut State, window: &mut Window, cx: &mut Context<Answer>) -> AnyElement {
    let l = Look::of(cx);
    let shown = frame::arrive(&mut state.since, window, cx);
    let data = state.data.clone();
    let slots = Slots::of(&data.cards);
    let cards: Vec<AnyElement> = data.cards.iter().enumerate().map(|(i, c)| one(at * 100 + i, c, along((i % 4) as f32 / 3.0, l), &data.cards, slots, l, cx)).collect();
    let group = SharedString::from(format!("cards{at}"));
    let row = div().id(("cards-row", at)).w_full().flex().items_stretch().gap(px(GAP)).overflow_x_scroll().track_scroll(&state.scroll).children(cards);
    // The arrows show with the pointer, on the side where there is more.
    let gone = -f32::from(state.scroll.offset().x);
    let most = f32::from(state.scroll.max_offset().x);
    let arrow = |step: i32, cx: &mut Context<Answer>| {
        let dark = l.paper.l < 0.5;
        let (name, tip) = if step < 0 { ("chevron-left", t!("Anteriores")) } else { ("chevron-right", t!("Siguientes")) };
        div().absolute().top_0().bottom_0().map(|d| if step < 0 { d.left(px(4.0)) } else { d.right(px(4.0)) }).flex().items_center().opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0))
            .child(tap(("cards-arrow", at * 2 + (step > 0) as usize), move |p, _, _| {
                div().relative().size(px(28.0 * p.scale)).rounded_full().flex().items_center().justify_center().child(crate::frost::frosted(14.0, 0.0, dark, vec![shadow(0.2, 6.0, 2.0)])).child(glyph(name, 14.0 * p.scale, l.ink))
            }).size(px(28.0)).aria_label(tip).on_click(cx.listener(move |a, _, _, cx| if let Some(Block::Cards(s)) = a.blocks.get_mut(at) {
                let offset = s.scroll.offset();
                let to = page(-f32::from(offset.x), step, f32::from(s.scroll.bounds().size.width), f32::from(s.scroll.max_offset().x));
                s.scroll.set_offset(point(px(-to), offset.y));
                cx.notify();
            })))
    };
    let before = (gone > 4.0).then(|| arrow(-1, cx));
    // Until it has been laid out it cannot tell, so the count does.
    let after = (if most > 0.0 { gone < most - 4.0 } else { data.cards.len() > 3 }).then(|| arrow(1, cx));
    let counted = if data.cards.len() == 1 { t!("1 opción").to_owned() } else { tf!("{} opciones", data.cards.len()) };
    div().w_full().opacity(shown).mt(px((1.0 - shown) * 8.0))
        .child(frame::shell(l).children(frame::head(data.title.as_deref(), counted, l)).child(div().relative().w_full().group(group.clone()).child(row).children(before).children(after)))
        .into_any_element()
}

fn one(key: usize, c: &Card, accent: Hsla, all: &[Card], slots: Slots, l: Look, cx: &mut Context<Answer>) -> AnyElement {
    let dark = l.paper.l < 0.5;
    let wash = accent.opacity(if dark { 0.16 } else { 0.10 });
    let soft = |words: String| div().w_full().truncate().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).child(words);
    // The room of a line that another card has.
    let gap = |high: f32| div().h(px(high)).flex_none();
    let badge = |ground: Hsla| c.badge.clone().map(|b| div().max_w_full().px(px(7.0)).h(px(18.0)).flex().items_center().rounded(crate::look::corner::SMALL).bg(ground).text_color(accent).text_size(px(10.5)).font_weight(FontWeight::SEMIBOLD).child(div().truncate().child(b)));
    let picture = c.image.as_ref().map(|u| frame::thumb(u, WIDE - 2.0, 112.0, 9.0, "photo", cx).w_full())
        // The others keep the same height, so the titles line up.
        .or_else(|| slots.picture.then(|| div().relative().h(px(112.0)).flex().items_center().justify_center().rounded(px(9.0)).bg(linear_gradient(180.0, linear_color_stop(wash, 0.0), linear_color_stop(accent.opacity(0.03), 1.0))).child(glyph("photo", 20.0, accent.opacity(0.7)))));
    // Without photos each option is told apart by its colour: a light from the top and a short stroke.
    let glow = (!slots.picture).then(|| div().absolute().top_0().left_0().right_0().h(px(72.0)).rounded(px(9.0)).bg(linear_gradient(180.0, linear_color_stop(wash, 0.0), linear_color_stop(accent.opacity(0.0), 1.0))));
    let stroke = (!slots.picture).then(|| div().w(px(20.0)).h(px(3.0)).mt(px(2.0)).mb(px(4.0)).flex_none().rounded_full().bg(accent));
    // On a photo the label needs a solid ground to be read.
    let top_badge = picture.is_some().then(|| badge(l.float)).flatten();
    let own_badge = (!slots.picture && slots.badge).then(|| match badge(wash) {
        Some(b) => div().flex().pb(px(2.0)).child(b),
        None => gap(20.0),
    });
    let price = if c.price.is_some() || c.before.is_some() {
        Some(div().w_full().flex().flex_wrap().items_baseline().gap_x(px(6.0)).pt(px(2.0)).font_features(frame::tabular())
            .children(c.price.clone().map(|p| div().text_size(px(19.0)).line_height(px(24.0)).font_weight(FontWeight::BOLD).child(p)))
            .children(c.before.clone().map(|p| div().text_size(px(11.5)).line_height(px(15.0)).text_color(l.soft).line_through().child(p))))
    } else { slots.price.then(|| gap(26.0)) };
    let facts = (!c.facts.is_empty()).then(|| div().w_full().flex().flex_col().pt(px(5.0)).children(c.facts.iter().map(|(k, v)| {
        let row = div().w_full().flex().py(px(4.0)).border_t_1().border_color(l.ink.opacity(0.09)).text_size(px(11.0)).line_height(px(14.0));
        let name = div().text_color(l.soft).child(k.clone());
        let value = div().font_weight(FontWeight::MEDIUM).font_features(frame::tabular());
        if stacked(all, k) {
            row.flex_col().gap(px(1.0)).child(name.w_full().truncate()).child(value.w_full().line_clamp(3).child(v.clone()))
        } else {
            row.items_center().gap(px(8.0)).child(name.flex_none()).child(value.flex_1().min_w_0().flex().justify_end().child(div().truncate().child(v.clone())))
        }
    })));
    let url = c.url.clone();
    let host = url.as_ref().map(|u| u.split('/').nth(2).unwrap_or_default().trim_start_matches("www.").to_owned());
    let group = SharedString::from(format!("result{key}"));
    div().id(("result", key)).group(group.clone()).relative().flex_shrink_0().flex_grow(1.0).w(px(WIDE)).max_w(px(260.0)).flex().flex_col().rounded(px(10.0)).border_1().border_color(l.ink.opacity(0.11)).bg(l.ink.opacity(0.025))
        .when(url.is_some(), |d| d.cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.055)).border_color(accent.opacity(0.55))))
        .children(glow)
        .children(picture.map(|p| p.children(top_badge.map(|b| div().absolute().top(px(6.0)).left(px(6.0)).right(px(6.0)).flex().child(b)))))
        .child(div().relative().flex_1().w_full().flex().flex_col().gap(px(3.0)).px(px(10.0)).py(px(9.0))
            .children(stroke)
            .children(own_badge)
            // Title and line under it share the reserved height, so a short title leaves no hole between them.
            .child(div().w_full().flex().flex_col().gap(px(3.0)).when(slots.long_title, |d| d.min_h(px(if slots.subtitle { 54.0 } else { 36.0 })))
                .child(div().w_full().line_clamp(2).text_size(px(13.5)).line_height(px(18.0)).font_weight(FontWeight::SEMIBOLD).child(c.title.clone()))
                .children(c.subtitle.clone().map(soft)))
            .when(slots.subtitle && !slots.long_title && c.subtitle.is_none(), |d| d.child(gap(15.0)))
            .children(frame::rating(c.rating, None, l).map(|s| s.text_size(px(11.5)).line_height(px(15.0))).or_else(|| slots.rating.then(|| gap(15.0))))
            .children(price)
            .children(facts)
            .child(div().flex_1())
            .children(host.map(|h| div().pt(px(5.0)).flex().items_center().gap(px(4.0)).text_size(px(10.5)).line_height(px(13.0)).text_color(l.soft).group_hover(group, |s| s.text_color(accent))
                .child(div().min_w_0().truncate().child(h)).child(glyph("arrow-up-right", 10.0, accent)))))
        .when_some(url, |d, u| d.on_click(move |_, window, cx| crate::pulls::links::follow(&u, window, cx)))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{Slots, page, stacked};
    use bruh_core::ui::Card;
    fn card(title: &str, fact: &str) -> Card {
        Card { title: title.into(), subtitle: None, image: None, price: None, before: None, rating: None, badge: None, facts: vec![("Soporte".into(), fact.into())], url: None }
    }
    #[test]
    fn a_long_fact_goes_under_its_name_in_every_card() {
        let all = [card("Básico", "Correo"), card("Pro", "Correo en menos de un día")];
        assert!(stacked(&all, "Soporte") && !stacked(&all[..1], "Soporte") && !stacked(&all, "Peso"));
    }
    #[test]
    fn a_card_keeps_the_place_of_what_another_has() {
        let mut all = [card("Básico", "Correo"), card("Profesional con todo incluido", "Correo")];
        all[1].price = Some("12 €".into());
        let slots = Slots::of(&all);
        assert!(slots.price && slots.long_title && !slots.rating && !slots.picture);
    }
    #[test]
    fn an_arrow_moves_whole_cards() {
        assert_eq!((page(0.0, 1, 620.0, 2000.0), page(408.0, -1, 620.0, 2000.0), page(0.0, -1, 300.0, 900.0)), (408.0, 0.0, 0.0));
        assert_eq!(page(816.0, 1, 620.0, 900.0), 900.0);
    }
}
