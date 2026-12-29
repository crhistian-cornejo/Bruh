//! Every app Bruh can ask, by kind, with a search field on top (`ConnectorList.swift`): a column of rows in the card and two columns
//! of cards in the big window.
use crate::speech::tip::Named as _;
use super::{choose, logo};
use crate::{feel, look::*, room::Room, scenery::loops::spinner, speech::brand};
use bruh_core::connectors::{Connector, Offer, Said, grouped, search};
use gpui::{prelude::*, *};
use gpui_component::{Sizable, input::Input};

const FEW: usize = 6;
const WIDEST: f32 = 940.0;

/// The blue of the system, for the word of what a click would do.
/// The plus of a row, filled under the pointer.
const FULL_PLUS: &str = "circle-plus-fill";

struct View<'a> { said: &'a Said, chosen: Option<Connector>, found: Vec<Connector>, offers: Vec<Offer>, searching: bool }

pub fn page(room: &mut Room, roomy: bool, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    if !room.parts.links.open {
        // Each time it opens it starts over.
        let s = &mut room.parts.links;
        (s.open, s.pending, s.all) = (true, false, false);
        s.scroll.set_offset(point(px(0.0), px(0.0)));
        for input in s.search.clone().into_iter().flatten() { if !input.read(cx).value().is_empty() { input.update(cx, |f, cx| f.set_value("", window, cx)); } }
    }
    // Placeholders are set once: they are written again when the language changes.
    if room.parts.links.lang != Some(bruh_lang::now()) {
        room.parts.links.lang = Some(bruh_lang::now());
        for (input, hint) in room.parts.links.search.clone().into_iter().flatten().zip(super::HINTS) { input.update(cx, |f, cx| f.set_placeholder(bruh_lang::tr(hint), window, cx)); }
    }
    let said = room.desk.connections.said();
    let query = room.parts.links.search.as_ref().map(|s| s[roomy as usize].read(cx).value().trim().to_owned()).unwrap_or_default();
    let view = View {
        found: search(&query, &said.connectors, |c| &c.name).into_iter().cloned().collect(),
        offers: search(&query, &said.offers, |o| &o.name).into_iter().cloned().collect(),
        chosen: room.parts.links.chosen.clone(), searching: !query.is_empty(), said: &said,
    };
    if roomy { wide(room, view, window, cx) } else { narrow(room, view, window, cx) }
}

/// The button of the header that asks again.
pub fn refresh_tool(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let loading = room.desk.connections.said().loading;
    let button = crate::sides::action("connectors-refresh", "rotate-cw", t!("Actualizar conexiones"), false, cx).when(loading, |b| b.opacity(0.45))
        .on_click(cx.listener(|room, _, _, cx| { room.desk.connections.refresh(true); cx.notify(); }));
    crate::speech::tip::tip("tip connectors-refresh", t!("Actualizar conexiones")).edge(crate::speech::tip::Edge::Trailing).below().child(button).into_any_element()
}

fn input(room: &Room, roomy: bool) -> Option<Input> {
    room.parts.links.search.as_ref().map(|s| Input::new(&s[roomy as usize]).appearance(false).bordered(false).xsmall().text_size(px(13.0)))
}
fn caption(words: &str, color: Hsla) -> Div { div().w_full().text_size(px(10.0)).line_height(px(13.0)).text_color(color).child(words.to_owned()) }
fn empty(words: &'static str, l: &Look) -> Div { div().w_full().flex().justify_center().text_color(l.soft).child(words) }

// MARK: In the card

/// The name of a group, with a line to the edge.
fn heading(words: &str, l: &Look) -> Div {
    div().h(px(24.0)).flex_none().px(px(7.0)).flex().items_center().gap(px(8.0))
        .child(div().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(words.to_owned()))
        .child(div().flex_1().h(px(1.0)).bg(l.ink.opacity(0.10)))
}
fn name(words: &str) -> Div { div().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(words.to_owned()) }

fn row(item: &Connector, on: bool, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let group = SharedString::from(format!("app {}", item.id));
    let flow = item.id == "local.flow";
    // «Usar» takes its place only under the pointer, and hides «MCP».
    let use_word = div().text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(l.ink).opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0)).child(t!("Usar"));
    let side = (!on).then(|| div().relative().flex().justify_end().child(use_word)
        .when(flow, |d| d.child(div().absolute().right_0().top_0().text_size(px(10.0)).text_color(l.soft).group_hover(group.clone(), |s| s.opacity(0.0)).child("MCP"))));
    let mark = div().relative().size(px(14.0)).flex_none().flex().items_center().justify_center();
    let mark = if on { mark.child(glyph("circle-check", 18.0, l.ink)) } else {
        mark.child(div().group_hover(group.clone(), |s| s.opacity(0.0)).child(glyph("circle-plus", 18.0, l.faint)))
            .child(div().absolute().opacity(0.0).group_hover(group.clone(), |s| s.opacity(1.0)).child(glyph(FULL_PLUS, 18.0, l.ink)))
    };
    let item = item.clone();
    div().id(group.clone()).group(group).h(px(34.0)).flex_none().px(px(7.0)).rounded(px(9.0)).flex().items_center().gap(px(10.0))
        .when(on, |d| d.bg(l.ink.opacity(0.05))).hover(|s| s.bg(l.ink.opacity(0.10))).aria_label(SharedString::from(tf!("Usar {name}", name = item.name)))
        .child(logo(&item.name, 24.0, &l)).child(name(&item.name)).child(div().flex_1().min_w(px(6.0))).children(side).child(mark)
        .on_click(cx.listener(move |room, _, window, cx| choose(room, item.clone(), window, cx))).into_any_element()
}

fn offer_row(offer: &Offer, said: &Said, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let group = SharedString::from(format!("offer {}", offer.id()));
    let busy = said.link.current.as_deref() == Some(offer.id().as_str());
    let line = if busy { said.link.step.clone() } else { offer.line.clone() };
    let words = div().min_w_0().flex().flex_col().child(name(&offer.name).line_height(px(15.0)))
        .child(div().truncate().text_size(px(10.5)).line_height(px(13.0)).text_color(l.soft).child(line));
    let chosen = offer.clone();
    div().id(group.clone()).group(group.clone()).h(px(38.0)).flex_none().px(px(7.0)).rounded(px(9.0)).flex().items_center().gap(px(10.0))
        .when(busy, |d| d.bg(l.ink.opacity(0.10))).hover(|s| s.bg(l.ink.opacity(0.10)))
        .child(logo(&offer.name, 24.0, &l)).child(words).child(div().flex_1().min_w(px(6.0)))
        .map(|d| if busy {
            d.child(spinner(SharedString::from(format!("link {}", offer.id())), l.soft))
                .child(cancel(cx))
        } else {
            let says = tf!("{verb} en {client} (navegador)", verb = bruh_lang::tr(offer.verb()), client = offer.client().name());
            d.child(brand::logo(Some(offer.client()), 12.0).opacity(0.6).group_hover(group.clone(), |s| s.opacity(1.0)))
                .child(div().flex_none().text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).group_hover(group.clone(), |s| s.text_color(l.ink)).child(bruh_lang::tr(offer.verb())))
                .says(says, "")
                .on_click(cx.listener(move |room, _, _, cx| { room.desk.connections.connect(chosen.clone()); cx.notify(); }))
        }).into_any_element()
}
fn cancel(cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    div().id("link-cancel").flex_none().text_size(px(11.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).hover(|s| s.opacity(0.7)).child(t!("Cancelar"))
        .on_click(cx.listener(|room, _, _, cx| { cx.stop_propagation(); room.desk.connections.cancel(); cx.notify(); }))
}

/// What is left to connect, the first ones and the rest behind a button.
fn missing(room: &mut Room, view: &View, window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let l = Look::of(cx);
    let list = &view.offers;
    // The one being connected stays in sight.
    let current = view.said.link.current.clone();
    let first: Vec<&Offer> = if view.searching { list.iter().take(8).collect() } else { list.iter().enumerate().filter(|(i, o)| *i < FEW || current.as_ref() == Some(&o.id())).map(|(_, o)| o).collect() };
    if first.is_empty() { return vec![]; }
    let mut all = vec![heading(t!("Por conectar"), &l).into_any_element()];
    if !view.said.link.problem.is_empty() { all.push(caption(&view.said.link.problem, l.wait).px(px(7.0)).into_any_element()); }
    let shown: Vec<String> = first.iter().map(|o| o.id()).collect();
    all.extend(first.into_iter().map(|o| offer_row(o, view.said, cx)));
    if view.searching || list.len() <= FEW { return all; }
    let open = room.parts.links.all;
    let rest: Vec<AnyElement> = list.iter().filter(|o| !shown.contains(&o.id())).map(|o| offer_row(o, view.said, cx)).collect();
    all.push(feel::drawer("connectors-rest", open, move |_, _| div().flex().flex_col().gap(px(1.0)).children(rest).into_any_element()).into_any_element());
    let words = if open { t!("Ver menos").to_owned() } else { tf!("Ver más ({n})", n = list.len() - FEW) };
    let turn = feel::follow("connectors-chevron", if open { 1.0 } else { 0.0 }, feel::smooth(0.25), window, cx);
    all.push(div().id("connectors-more").h(px(32.0)).flex_none().rounded(px(9.0)).flex().items_center().justify_center().gap(px(5.0)).text_color(l.ink).text_size(px(12.0)).font_weight(FontWeight::MEDIUM)
        .hover(|s| s.bg(l.ink.opacity(0.10))).child(words).child(glyph("chevron-down", 12.0, l.ink).rotate(radians(turn * std::f32::consts::PI)))
        .on_click(cx.listener(|room, _, _, cx| { room.parts.links.all = !room.parts.links.all; cx.notify(); })).into_any_element());
    all
}

fn narrow(room: &mut Room, view: View, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let field = div().flex_none().h(px(30.0)).px(px(8.0)).rounded_full().bg(l.ink.opacity(0.06)).flex().items_center().gap(px(6.0))
        .child(glyph("search", 16.0, l.soft)).child(div().flex_1().min_w_0().children(input(room, false)));
    let mut rows: Vec<AnyElement> = vec![];
    if view.found.is_empty() && view.offers.is_empty() && !view.said.loading { rows.push(empty(t!("Sin coincidencias"), &l).into_any_element()); }
    if view.searching {
        rows.extend(view.found.iter().map(|c| row(c, view.chosen.as_ref() == Some(c), cx)));
    } else {
        for (group, all) in grouped(&view.found) {
            rows.push(heading(group.title(), &l).into_any_element());
            rows.extend(all.iter().map(|c| row(c, view.chosen.as_ref() == Some(c), cx)));
        }
    }
    let rest = missing(room, &view, window, cx);
    rows.extend(rest);
    if !view.said.error.is_empty() { rows.push(caption(&view.said.error, l.wait).into_any_element()); }
    div().size_full().flex().flex_col().gap(px(8.0)).text_size(px(13.0)).line_height(px(16.0)).child(field)
        .child(div().id("connectors-list").flex_1().min_h_0().overflow_y_scroll().track_scroll(&room.parts.links.scroll).flex().flex_col().gap(px(1.0)).children(rows))
        .into_any_element()
}

// MARK: In the big window

/// Its mark on a soft square.
fn tile(name: &str, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let paper: Hsla = if l.ink.l > 0.5 { rgb(0x1e1e1e).into() } else { gpui::white() };
    div().size(px(46.0)).flex_none().flex().items_center().justify_center().rounded(px(12.0)).bg(paper.opacity(0.9)).border_1().border_color(l.ink.opacity(0.09)).child(logo(name, 26.0, &l))
}
fn title_of(name: &str) -> Div { div().min_w_0().truncate().text_size(px(14.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(name.to_owned()) }
fn under(words: String, l: &Look) -> Div { div().min_w_0().truncate().text_size(px(12.5)).line_height(px(16.0)).text_color(l.soft).child(words) }
fn big() -> Div { div().h(px(70.0)).w_full().px(px(10.0)).rounded(px(14.0)).flex().items_center().gap(px(13.0)) }

fn card(item: &Connector, on: bool, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let group = SharedString::from(format!("card {}", item.id));
    let head = div().min_w_0().flex().items_center().gap(px(6.0)).child(title_of(&item.name))
        .when(item.id == "local.flow", |d| d.child(div().text_size(px(10.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child("MCP")));
    let says = if on { t!("Ya elegido").to_owned() } else { tf!("Usar {name}", name = item.name) };
    let mark = div().flex_none().child(glyph(if on { "check" } else { "plus" }, 18.0, l.ink).bold(false))
        .when(!on, |d| d.opacity(0.7).group_hover(group.clone(), |s| s.opacity(1.0)));
    let pick = item.clone();
    big().id(group.clone()).group(group).when(on, |d| d.bg(l.ink.opacity(0.04))).hover(|s| s.bg(l.ink.opacity(0.06)))
        .child(tile(&item.name, cx)).child(div().min_w_0().flex().flex_col().gap(px(3.0)).child(head).child(under(item.blurb().to_owned(), &l))).child(div().flex_1().min_w(px(8.0))).child(mark)
        .says(says, "").on_click(cx.listener(move |room, _, window, cx| choose(room, pick.clone(), window, cx))).into_any_element()
}
fn offer_card(offer: &Offer, said: &Said, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let group = SharedString::from(format!("card offer {}", offer.id()));
    let busy = said.link.current.as_deref() == Some(offer.id().as_str());
    let line = if busy { said.link.step.clone() } else { offer.line.clone() };
    let chosen = offer.clone();
    big().id(group.clone()).group(group.clone()).when(busy, |d| d.bg(l.ink.opacity(0.06))).hover(|s| s.bg(l.ink.opacity(0.06)))
        .child(tile(&offer.name, cx)).child(div().min_w_0().flex().flex_col().gap(px(3.0)).child(title_of(&offer.name)).child(under(line, &l))).child(div().flex_1().min_w(px(8.0)))
        .map(|d| if busy {
            d.child(spinner(SharedString::from(format!("linked {}", offer.id())), l.soft)).child(cancel(cx).text_size(px(11.5)))
        } else {
            let says = tf!("{verb} en {client} (navegador)", verb = bruh_lang::tr(offer.verb()), client = offer.client().name());
            d.child(div().flex_none().h(px(28.0)).px(px(11.0)).rounded_full().bg(l.ink.opacity(0.07)).group_hover(group.clone(), |s| s.bg(l.ink.opacity(0.12))).flex().items_center().gap(px(5.0))
                    .child(brand::logo(Some(offer.client()), 12.0)).child(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).child(bruh_lang::tr(offer.verb()))))
                .says(says, "")
                .on_click(cx.listener(move |room, _, _, cx| { room.desk.connections.connect(chosen.clone()); cx.notify(); }))
        }).into_any_element()
}
/// Two columns of equal width.
fn grid(cards: Vec<AnyElement>) -> Div {
    let mut rows = div().flex().flex_col().gap(px(2.0));
    let mut cards = cards.into_iter();
    while let Some(left) = cards.next() {
        let half = |one: Option<AnyElement>| div().flex_1().flex_basis(px(0.0)).min_w_0().children(one);
        rows = rows.child(div().flex().gap(px(18.0)).child(half(Some(left))).child(half(cards.next())));
    }
    rows
}
fn tab(title: &'static str, count: usize, on: bool, pending: bool, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    div().id(title).h(px(32.0)).px(px(14.0)).rounded_full().flex().items_center().gap(px(5.0)).when(on, |d| d.bg(l.ink.opacity(0.07)))
        .child(div().text_size(px(13.0)).when(on, |d| d.font_weight(FontWeight::SEMIBOLD)).text_color(if on { l.ink } else { l.soft }).child(title))
        .child(div().text_size(px(11.5)).text_color(l.faint).child(count.to_string()))
        .on_click(cx.listener(move |room, _, _, cx| { room.parts.links.pending = pending; room.parts.links.scroll.set_offset(point(px(0.0), px(0.0))); cx.notify(); })).into_any_element()
}

fn wide(room: &mut Room, view: View, _: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let clear = view.searching.then(|| div().id("connectors-clear").flex_none().child(glyph("circle-x", 16.0, l.faint))
        .on_click(cx.listener(|room, _, window, cx| if let Some(s) = &room.parts.links.search { s[1].clone().update(cx, |f, cx| f.set_value("", window, cx)); })));
    let field = div().w(px(280.0)).h(px(36.0)).flex_shrink(1.0).min_w_0().px(px(14.0)).rounded_full().border_1().border_color(l.ink.opacity(0.14)).flex().items_center().gap(px(8.0))
        .child(glyph("search", 16.0, l.soft)).child(div().flex_1().min_w_0().children(input(room, true))).children(clear);
    let top = div().flex_none().px(px(22.0)).pt(px(4.0)).flex().items_center().gap(px(12.0))
        .child(div().text_size(px(26.0)).line_height(px(31.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Conectores"))).child(div().flex_1().min_w(px(12.0))).child(field).child(refresh_tool(room, cx));
    let pending = room.parts.links.pending && !view.said.offers.is_empty();
    let tabs = (!view.said.offers.is_empty()).then(|| div().flex_none().px(px(22.0)).pt(px(16.0)).flex().items_center().gap(px(4.0))
        .child(tab(t!("Conectados"), view.found.len(), !pending, false, cx)).child(tab(t!("Por conectar"), view.offers.len(), pending, true, cx)).child(div().flex_1())
        .when(view.said.loading, |d| d.child(spinner("connectors-loading", l.soft))));
    let mut body = div().flex().flex_col();
    if pending {
        if !view.said.link.problem.is_empty() { body = body.child(caption(&view.said.link.problem, l.wait).mb(px(8.0))); }
        body = body.child(grid(view.offers.iter().map(|o| offer_card(o, view.said, cx)).collect()));
    } else if view.found.is_empty() && !view.said.loading {
        body = body.child(empty(if view.searching { t!("Sin coincidencias") } else { t!("Aún no hay conectores") }, &l).pt(px(40.0)));
    } else if view.searching {
        body = body.child(grid(view.found.iter().map(|c| card(c, view.chosen.as_ref() == Some(c), cx)).collect()));
    } else {
        for (n, (group, all)) in grouped(&view.found).into_iter().enumerate() {
            body = body.child(div().flex().items_baseline().gap(px(6.0)).pt(px(if n == 0 { 4.0 } else { 26.0 })).pb(px(8.0))
                .child(div().text_size(px(17.0)).line_height(px(21.0)).font_weight(FontWeight::SEMIBOLD).child(group.title()))
                .child(div().text_size(px(13.0)).text_color(l.faint).child(all.len().to_string())))
                .child(grid(all.iter().map(|c| card(c, view.chosen.as_ref() == Some(c), cx)).collect()));
        }
    }
    if !view.said.error.is_empty() { body = body.child(caption(&view.said.error, l.wait).pt(px(10.0))); }
    div().size_full().flex().justify_center().child(div().w_full().max_w(px(WIDEST)).h_full().flex().flex_col().text_size(px(13.0)).line_height(px(16.0))
        .child(top).children(tabs).child(div().flex_none().mt(px(14.0)).h(px(1.0)).w_full().bg(l.ink.opacity(0.08)))
        .child(div().id("connectors-grid").flex_1().min_h_0().overflow_y_scroll().track_scroll(&room.parts.links.scroll).px(px(22.0)).py(px(16.0)).child(body))).into_any_element()
}
