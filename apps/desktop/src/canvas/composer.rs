//! What to do with the place or the piece selected (`CanvasBox.swift`), with the starters of an empty canvas and the little
//! bar of a design being tried.
use super::{header, menus, view::{come, floating, hover, menu_button, paint}, *};
use crate::{look::*, room::{Room, Side}, speech::{Edge, tip::Named as _}, typing::{controls, menu::{self, Entry}, pill::COMPOSER, voice}};
use bruh_core::board::{Kind, Piece, Role, design, make};
use gpui_component::ActiveTheme;

fn element(room: &Room) -> bool { room.parts.canvas.studio.as_ref().and_then(|s| s.pick.as_ref()).is_some_and(|p| p.n.is_some()) }
/// What the box is about: the place asked for, or the piece selected.
fn target(room: &Room) -> Option<(Option<String>, bool)> {
    let s = room.parts.canvas.studio.as_ref()?;
    if !s.ready || s.open.is_some() { return None; }
    s.pick.as_ref().filter(|p| !s.busy(&p.piece) && s.board.piece(&p.piece).is_some() && s.live.as_deref() != Some(&p.piece)).map(|p| (Some(p.piece.clone()), false))
}
/// The piece of the box, none for a place.
pub fn subject(room: &Room) -> Option<Piece> {
    let s = room.parts.canvas.studio.as_ref()?;
    s.picked().cloned()
}
fn hint(room: &Room, piece: Option<&Piece>) -> &'static str {
    let Some(piece) = piece else {
        return t!("¿Qué debería ser?");
    };
    match piece.kind {
        Kind::Text => t!("Escribe una idea, un guion o el estilo que quieres"),
        Kind::Page => if element(room) { t!("¿Qué cambio en este elemento?") } else if piece.html.is_empty() { t!("¿Qué debería ser?") } else { t!("¿Qué cambio?") },
        Kind::Image => t!("Describe la imagen"),
        Kind::Video => if follows(room, &piece.id) { t!("¿Qué pasa después?") } else { t!("Describe la escena, la cámara y el sonido") },
        Kind::Character => t!("Describe al personaje: edad, ropa, rasgos, estilo"),
        Kind::Film => "",
    }
}

/// The chat is in sight, so what is made is described there: there is one field, not two.
fn beside(room: &Room) -> bool { room.side == Some(Side::Canvas) && room.parts.stage.roomy() }
/// The piece the field of the chat describes now: one still to be made, or one that is asked for again. With anything else that is
/// picked, the chat talks to Bruh about it: a question must never spend credits on a picture.
pub fn asks(room: &Room) -> Option<Piece> {
    if !beside(room) || room.goal || room.comparing || room.parts.speech.quote.is_some() { return None; }
    target(room)?;
    subject(room).filter(|p| p.made() && (p.empty() || room.parts.canvas.ui.again.as_deref() == Some(&p.id)))
}
/// What the field of the chat says while it is empty.
pub fn asking(room: &Room) -> Option<&'static str> { asks(room).map(|p| hint(room, Some(&p))) }
/// Makes what the chat describes. `false` when the message is for Bruh.
pub fn told(room: &mut Room, words: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let Some(piece) = asks(room) else { return false };
    // A command is of the chat, and only pictures can be a reference.
    if words.starts_with('/') || !room.files.iter().all(|f| crate::typing::tray::is_image(f)) { return false; }
    if words.is_empty() && room.files.is_empty() && nothing(room, Some(&piece), cx) { return true; }
    let Some(ask) = room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone()) else { return false };
    let files: Vec<std::path::PathBuf> = std::mem::take(&mut room.files).into_iter().map(Into::into).collect();
    let said = if words.is_empty() { piece.prompt.clone() } else { words.to_owned() };
    room.clean(window, cx);
    room.parts.canvas.ui.again = None;
    ask.update(cx, |f, cx| f.set_value(said.clone(), window, cx));
    if files.is_empty() { super::making::send(room, said, window, cx); }
    else {
        // It goes as soon as its references are kept.
        if let Some(s) = &mut room.parts.canvas.studio { s.held = Some(said); }
        super::refs::refer(room, files, cx);
    }
    true
}
/// The prompt of what is made goes to the chat, to change it there. A message half written is not touched.
fn again(room: &mut Room, piece: &Piece, window: &mut Window, cx: &mut Context<Room>) {
    room.parts.canvas.ui.again = Some(piece.id.clone());
    let words = piece.prompt.clone();
    room.fields.text.clone().update(cx, |f, cx| { if f.value().trim().is_empty() { f.set_value(words, window, cx); } f.focus(window, cx); });
    cx.notify();
}

/// Keeps the text of the fields with what the box is about.
pub fn sync(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // While the hand holds something the keyboard does not jump to the box.
    if room.parts.canvas.ui.drag.is_some() { return; }
    let now = target(room);
    let piece = subject(room);
    let Some((ask, note)) = room.parts.canvas.ui.fields.as_ref().map(|f| (f.ask.clone(), f.note.clone())) else { return };
    // The whole prompt changes by itself when a model writes it.
    let field = room.parts.canvas.ui.fields.as_ref().unwrap().detail.clone();
    let words = piece.as_ref().map(|p| p.detail.clone()).unwrap_or_default();
    if now == room.parts.canvas.ui.boxed && field.read(cx).value() != words.as_str() { field.update(cx, |f, cx| f.set_value(words.clone(), window, cx)); }
    if now != room.parts.canvas.ui.boxed {
        room.parts.canvas.ui.boxed = now.clone();
        room.parts.canvas.ui.again = None;
        room.parts.canvas.ui.linking = false;
        room.parts.canvas.ui.naming = None;
        (room.parts.canvas.ui.detailed, room.parts.canvas.ui.copied) = (false, false);
        field.update(cx, |f, cx| f.set_value(words, window, cx));
        let had = ask.read(cx).focus_handle(cx).is_focused(window) || note.read(cx).focus_handle(cx).is_focused(window);
        // The arrows and the keys keep working on the canvas until the user writes. A question is answered at once.
        let take = match &now { Some((_, true)) => true, Some(_) => piece.as_ref().is_some_and(Piece::empty), None => false };
        let chat = take && beside(room) && piece.as_ref().is_some_and(Piece::made);
        match &piece {
            Some(p) if p.kind == Kind::Text => note.update(cx, |f, cx| { f.set_value(p.prompt.clone(), window, cx); if take { f.focus(window, cx) } }),
            other => {
                let start = other.as_ref().filter(|p| p.kind != Kind::Page).map(|p| p.prompt.clone()).unwrap_or_default();
                ask.update(cx, |f, cx| { if other.is_some() || !f.value().is_empty() && now.is_none() { f.set_value(start, window, cx); } if take && !chat { f.focus(window, cx) } });
            }
        }
        if chat { room.fields.text.clone().update(cx, |f, cx| f.focus(window, cx)); }
        if !take && had { if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); } }
    }
}

/// Whether there is nothing to send.
fn nothing(room: &Room, piece: Option<&Piece>, cx: &App) -> bool {
    let Some(fields) = &room.parts.canvas.ui.fields else { return true };
    let s = room.parts.canvas.studio.as_ref().unwrap();
    fields.ask.read(cx).value().trim().is_empty() && !piece.is_some_and(|p| p.made() && (s.fed(&p.id) || !p.detail.trim().is_empty() || writes(room) && s.board.sources(&p.id).iter().any(|x| x.kind != Kind::Text)))
}
fn writes(room: &Room) -> bool { super::making::writer(room).is_some() }
/// Only the whole prompt, without making anything yet.
fn only_prompt(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    // What is written in the chat about it is what is written better.
    let words = room.fields.text.read(cx).value().trim().to_string();
    if asks(room).is_some() && !words.is_empty() {
        let Some(ask) = room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone()) else { return };
        ask.update(cx, |f, cx| f.set_value(words, window, cx));
        room.fields.text.clone().update(cx, |f, cx| f.set_value("", window, cx));
    }
    if let Some(s) = &mut room.parts.canvas.studio { s.only = true; }
    send(room, window, cx);
    if let Some(s) = room.parts.canvas.studio.as_mut().filter(|s| s.held.is_none()) { s.only = false; }
}
/// Puts «@name» where the user is writing.
pub fn mention(room: &mut Room, name: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some(ask) = asks(room).map(|_| room.fields.text.clone()).or_else(|| room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone())) else { return };
    let name = name.to_owned();
    ask.update(cx, |f, cx| {
        let now = f.value().to_string();
        let gap = if now.is_empty() || now.ends_with(char::is_whitespace) { "" } else { " " };
        f.set_value(format!("{now}{gap}@{name} "), window, cx);
        f.focus(window, cx);
    });
}
pub fn send(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let piece = subject(room);
    if room.parts.canvas.studio.is_none() || nothing(room, piece.as_ref(), cx) { return; }
    let Some(ask) = room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone()) else { return };
    let said = ask.read(cx).value().to_string();
    if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); }
    super::making::send(room, said, window, cx);
}

/// How wide the box is, with the air at its sides.
fn width(room: &Room) -> f32 {
    380f32.min(room.parts.canvas.ui.across - 32.0)
}
/// A design is asked for and changed from the chat, which takes with it what is selected: the box has only its tools.
fn asks_chat(piece: &Piece) -> bool { piece.kind == Kind::Page }
/// The field that asks, when the box has it.
pub fn field(room: &Room) -> Option<Entity<TextareaState>> {
    target(room)?;
    if subject(room).is_some_and(|p| matches!(p.kind, Kind::Text | Kind::Film) || asks_chat(&p) || p.made() && beside(room)) { return None; }
    room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone())
}
/// Dictates into the box, or ends it.
fn dictate(room: &mut Room, cx: &mut Context<Room>) {
    let begins = room.dictated.is_none();
    room.dictate(cx);
    if begins { room.parts.canvas.ui.dictates = true; }
}

/// The composer of the chat, asking for a design or for what is made.
pub fn draw(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let (p, l) = (paint(cx), Look::of(cx));
    let piece = subject(room);
    let kind = piece.as_ref().map(|p| p.kind);
    let refers = matches!(kind, Some(Kind::Image | Kind::Character | Kind::Video));
    let (text, film) = (kind == Some(Kind::Text), kind == Some(Kind::Film));
    let chat = beside(room) && piece.as_ref().is_some_and(Piece::made);
    let wide = width(room);
    if let Some(piece) = piece.as_ref().filter(|p| asks_chat(p)) {
        let row = top(room, piece, window, cx);
        return div().w_full().flex().justify_center().child(floating(19.0, cx).id("canvas-box").w_full().max_w(px(wide)).pl(px(12.0)).pr(px(6.0)).py(px(5.0)).occlude().child(row));
    }
    // What is dictated takes the place of the field and its buttons.
    let speaking = super::dictating(room).and_then(|_| room.dictated.clone()).map(|words| voice::dictation(room, words, window, cx));
    let active = speaking.is_some();
    let lit = active || room.parts.canvas.ui.dictates && voice::swelling(room, cx);
    let inner = lit.then(|| voice::inner_glow(room, active, window, cx));
    let glow = lit.then(|| voice::glow(room, active, window, cx));

    let fields = room.parts.canvas.ui.fields.as_ref().unwrap();
    let field = if text { fields.note.clone() } else { fields.ask.clone() };
    let blank = field.read(cx).value().is_empty();
    let full = !blank || refers && room.parts.canvas.studio.as_ref().is_some_and(|s| !s.refs.is_empty());
    let (line, near) = window.with_id("canvas-box-rim", |window| crate::room::rim(full, false, window, cx));
    // The ground of the field of a new chat. What is under it here are designs, so none of them shows through.
    crate::scenery::over_land(1.0);
    let ground = p.control.blend(crate::scenery::field(0.06, cx));
    crate::scenery::over_land(0.0);
    let radius = crate::dressing::field(COMPOSER);
    let at = room.parts.canvas.ui.box_at.clone();
    let mut card = div().id("canvas-box").relative().w_full().max_w(px(wide)).flex().flex_col().gap(px(5.0)).p(px(7.0)).rounded(px(radius)).bg(ground).border_1().border_color(line).occlude()
        .on_hover(move |on, _, cx| near.update(cx, |v, cx| { *v = *on; cx.notify(); }))
        .child(canvas(move |b, _, _| at.set(b), |_, _, _, _| {}).absolute().inset_0())
        .children(inner);
    if let Some(piece) = &piece { card = card.child(div().pl(px(4.0)).child(top(room, piece, window, cx))); }
    if let Some(piece) = piece.as_ref().filter(|p| p.made()) { super::making::settle(room); card = card.children(with(room, piece, cx)); }
    let s = room.parts.canvas.studio.as_ref().unwrap();
    if refers && (!s.refs.is_empty() || room.parts.canvas.ui.linking) { card = card.child(super::refs::shelf(room, cx)); }
    if chat { card = card.children(prompt(room, piece.as_ref().unwrap(), cx)); }
    if !film && !active && !chat {
        let me = cx.entity().downgrade();
        // A pasted picture is a reference; the words stay with the field.
        let area = plain_area(&field).text_size(text::LEAD).token(voice::token).on_paste(move |item, _, cx| me.update(cx, |room, cx| super::refs::take(room, item, cx)).unwrap_or_default());
        let area = room.parts.canvas.ui.grow.around(div().min_h(px(29.0)).flex().flex_col().justify_center().child(area), window, cx);
        // The placeholder of the library is cut in one line: this one wraps, and gives the box its height while nothing is written.
        card = card.child(if blank {
            div().relative().child(div().min_h(px(29.0)).px(px(4.0)).py(px(4.5)).text_size(text::LEAD).line_height(px(20.0)).text_color(cx.theme().muted_foreground).child(hint(room, piece.as_ref())))
                .child(div().absolute().top_0().left_0().right_0().child(area))
        } else { div().child(area) });
    }
    if let Some(piece) = piece.as_ref().filter(|p| p.made()) {
        card = card.children(ideas(room, piece, cx)).children(detail(room, piece, cx)).child(who(room, piece, cx));
    }
    card = card.children(speaking);
    if !text && !active {
        // What is made has more to choose, and in a narrow canvas its button goes to a line of its own instead of out of the card.
        let made = piece.as_ref().is_some_and(|p| p.made());
        let mut row = div().flex().items_center().gap(px(5.0)).when(made, |d| d.flex_wrap());
        if refers { row = row.child(super::refs::attach(room, cx)); }
        row = row.children(tools(room, piece.as_ref(), cx));
        let mut end = div().ml_auto().flex_none().flex().items_center().gap(px(5.0));
        if piece.as_ref().is_some_and(|p| p.made() && p.detail.is_empty() && writes(room) && super::making::maker(room, p.kind).is_some()) {
            end = end.child(controls::hover("box-only", 28.0, transparent_black(), move |p| controls::sym("sparkles", 18.0 * p.scale, l.ink), cx).says(t!("Escribir solo el prompt"), "").aria_label(t!("Escribir solo el prompt"))
                .on_click(cx.listener(|room, _, window, cx| only_prompt(room, window, cx))));
        }
        if !film && !chat {
            end = end.child(controls::hover("box-dictate", 28.0, transparent_black(), move |p| controls::sym("mic", 18.0 * p.scale, l.ink), cx).says(t!("Dictar"), "").aria_label(t!("Dictar"))
                .on_click(cx.listener(|room, _, _, cx| dictate(room, cx))));
        }
        // The chat has its own button: this one is for what can be made without writing.
        let writing = chat && asks(room).is_some() && !room.fields.text.read(cx).value().trim().is_empty();
        if !chat || !writing && !nothing(room, piece.as_ref(), cx) { end = end.child(button(room, piece.as_ref(), window, cx)); }
        card = card.child(row.child(end));
    }
    card = card.child(crate::finish::lip(radius, -1.0, crate::finish::edge_light(&l))).children(glow);
    if refers {
        let aim = p.primary.opacity(0.35);
        card = card.drag_over::<ExternalPaths>(move |s, _, _, _| s.border_color(aim).border_dashed().border_2())
            // Pictures dropped here are references, not pieces of the canvas.
            .on_drop(cx.listener(|room, paths: &ExternalPaths, _, cx| { cx.stop_propagation(); super::refs::refer(room, paths.paths().to_vec(), cx) }));
    }
    div().w_full().flex().justify_center().child(card)
}

/// 26×26, icon of 16, secondary.
fn small(id: &'static str, icon: &'static str, name: impl Into<SharedString>, edge: Edge, cx: &App, run: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> impl IntoElement {
    let soft = Look::of(cx).soft;
    hover(id, name, "", edge, cx, move |s| div().size(px(26.0 * s)).flex().items_center().justify_center().child(glyph(icon, 16.0 * s, soft))).click(run).done()
}
fn picked_menu(id: &'static str, icon: &'static str, name: impl Into<SharedString>, on: bool, edge: Edge, cx: &App, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static) -> impl IntoElement {
    let l = Look::of(cx);
    menu_button(id, name, edge, true, cx, entries, div().size(px(26.0)).flex().items_center().justify_center().child(glyph(icon, 16.0, if on { paint(cx).primary } else { l.soft })))
}

fn top(room: &mut Room, piece: &Piece, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let p = paint(cx);
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let pick = s.pick.clone().unwrap_or_default();
    let element = pick.n.is_some();
    let hop = s.hop(&pick).and_then(|h| s.board.piece(&h.to)).map(|p| p.name.clone());
    let me = cx.entity().downgrade();
    let id = piece.id.clone();
    let mut row = div().flex().items_center().gap(px(2.0));
    if element {
        let name = if pick.name.is_empty() { format!("<{}>", pick.tag) } else { pick.name.clone() };
        row = row.child(div().min_w_0().flex().items_center().gap(px(5.0)).text_size(px(12.0))
            .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(name))
            .child(div().min_w_0().truncate().text_color(l.soft).child(tf!("en {name}", name = piece.name))));
    } else {
        row = row.child(div().pr(px(4.0)).child(glyph(piece.kind.symbol(), 14.0, l.soft))).child(header::name_field(room, &piece.id, &piece.name, 12.0, window, cx));
    }
    row = row.child(div().flex_1().min_w(px(6.0)));
    if element {
        let (a, b) = (me.clone(), me.clone());
        let of = id.clone();
        row = row.child(picked_menu("box-moods", "cursorarrow.rays", t!("Ver sus estados"), false, Edge::Center, cx, move |_, cx| menus::moods(a.clone(), Some(of.clone()), "", cx)));
        let of = id.clone();
        row = row.child(picked_menu("box-leads", "arrow.turn.up.right", hop.map_or(t!("Enlazarlo con otra pantalla").into(), |n| tf!("Lleva a «{name}»", name = n)), s_hop(room, &pick), Edge::Center, cx, move |_, cx| b.update(cx, |room, cx| menus::leads(room, &of, cx)).unwrap_or_default()));
        row = row.child(small("box-component", "square.on.square.dashed", t!("Crear un componente con esto"), Edge::Trailing, cx, cx.listener(|room, _, _, cx| super::shot::component(room, cx))));
    } else {
        // What it will cost is in sight before asking for it, and changes with the length and the size.
        if let Some(n) = cost(room, piece) {
            row = row.child(crate::speech::tip("box-cost", tf!("Crear con Google Flow: hasta {n} créditos", n = n)).below()
                .child(div().id("box-price").pr(px(4.0)).text_size(px(11.5)).whitespace_nowrap().text_color(l.soft).child(tf!("Hasta {n} créditos", n = n))));
        }
        // With the inspector in sight, the versions are there.
        if !piece.label().is_empty() && !room.parts.canvas.ui.inspecting {
            let (a, of) = (me.clone(), id.clone());
            row = row.child(menu_button("box-version", t!("Volver a otra versión o compararlas"), Edge::Center, true, cx,
                move |_, cx| a.update(cx, |room, cx| menus::versions(room, &of, cx)).unwrap_or_default(),
                div().h(px(20.0)).px(px(7.0)).flex().items_center().gap(px(3.0)).rounded(crate::look::corner::SMALL).bg(p.accent.opacity(0.12)).text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.accent)
                    .child(piece.label()).child(glyph("chevron.down", 10.0, p.accent).bold(true))));
        }
        if piece.kind == Kind::Page && !piece.empty() {
            let of = id.clone();
            row = row.child(small("box-try", "play.fill", t!("Probarlo aquí"), Edge::Center, cx, cx.listener(move |room, _, _, cx| { super::open::try_here(room, &of, cx) })));
            let (a, of) = (me.clone(), id.clone());
            row = row.child(picked_menu("box-leads", "arrow.turn.up.right", t!("Enlazarlo con otra pantalla"), s_hop(room, &pick), Edge::Center, cx, move |_, cx| a.update(cx, |room, cx| menus::leads(room, &of, cx)).unwrap_or_default()));
        }
        if !piece.empty() && !matches!(piece.kind, Kind::Text | Kind::Film) {
            let of = id.clone();
            row = row.child(small("box-open", "maximize-2", if piece.kind == Kind::Page { t!("A su tamaño real, con su código") } else { t!("Abrir") }, Edge::Center, cx,
                cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.enter(&of); } cx.notify(); })));
        }
        let (a, of) = (me.clone(), id.clone());
        row = row.child(picked_menu("box-more", "ellipsis", t!("Más"), false, Edge::Trailing, cx, move |_, cx| a.update(cx, |room, cx| menus::actions(room, &of, cx)).unwrap_or_default()));
    }
    row.into_any_element()
}
/// A clip that goes on from another.
fn follows(room: &Room, id: &str) -> bool { room.parts.canvas.studio.as_ref().is_some_and(|s| make::cast(&s.board, id).iter().any(|c| c.kind == Kind::Video && c.role == Role::First)) }
/// The credits Flow may spend with the clip as it is now. Nothing when another one makes it.
fn cost(room: &Room, piece: &Piece) -> Option<u32> {
    (piece.kind == Kind::Video && super::making::maker(room, piece.kind) == Some(make::Maker::Flow)).then(|| bruh_core::flow::price(piece.seconds as u32, piece.quality.as_deref()))
}
fn s_hop(room: &Room, pick: &super::studio::Pick) -> bool { room.parts.canvas.studio.as_ref().is_some_and(|s| s.hop(pick).is_some()) }

/// A button with a menu, as the ones in the row of the chat. A value that says itself (`16:9`, `6 s`) goes without an icon.
fn pill(id: &'static str, title: String, icon: &'static str, name: &'static str, cx: &App, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static) -> AnyElement {
    let ink = Look::of(cx).ink;
    let bare = title.is_empty();
    let face = crate::feel::tap(SharedString::from(format!("{id}-face")), move |p, _, _| div().relative().h(px(28.0 * p.scale)).flex().items_center().justify_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON)
        .map(|d| if bare { d.w(px(28.0 * p.scale)) } else { d.px(px(9.0)) }).text_size(px(12.0 * p.scale)).font_weight(FontWeight::MEDIUM).text_color(ink)
        .when(!icon.is_empty(), |d| d.child(glyph(icon, if bare { 18.0 } else { 16.0 } * p.scale, ink)))
        .when(!bare, |d| d.child(div().whitespace_nowrap().child(title)))
        .child(controls::glow(p, ink))).h(px(28.0));
    let open = menu::is_open(cx);
    menu::trigger(id, false, entries, face).when(!open, |d| d.says(name, "")).aria_label(name).into_any_element()
}
/// A row that changes the piece and draws again.
fn set(me: &WeakEntity<Room>, id: &str, what: &'static str, title: impl Into<SharedString>, on: bool, change: impl Fn(&mut Piece) + 'static) -> Entry {
    let (me, id) = (me.clone(), id.to_owned());
    Entry::row(title, move |_, cx| { let _ = me.update(cx, |room, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.update(&id, Some(what), |p| change(p)); } cx.notify(); }); }).on(on)
}
fn tools(room: &mut Room, piece: Option<&Piece>, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let l = Look::of(cx);
    let me = cx.entity().downgrade();
    let Some(piece) = piece else { return vec![] };
    let id = piece.id.clone();
    match piece.kind {
        Kind::Page => vec![],
        Kind::Film => {
            let (ratio, at) = (piece.ratio.clone(), me.clone());
            let words = if piece.empty() { t!("Conecta vídeos o imágenes aquí").to_owned() } else { super::Studio::summary(piece) };
            let mut all = vec![];
            // With the inspector in sight, the shape is there.
            if !room.parts.canvas.ui.inspecting { all.push(pill("box-ratio", piece.ratio.clone(), "", t!("Proporción del vídeo final"), cx, move |_, _| design::FILMS.iter().map(|r| { let r: &'static str = r; set(&at, &id, t!("Cambiar la proporción"), format!("{r}  {}", design::named(r)), ratio == r, move |p| p.shape(r)) }).collect())); }
            all.push(div().min_w_0().truncate().text_size(px(11.5)).text_color(l.soft).child(words).into_any_element());
            all
        }
        Kind::Text => vec![],
        _ => {
            let video = piece.kind == Kind::Video;
            let (ratio, at, of) = (piece.ratio.clone(), me.clone(), id.clone());
            let mut all = vec![];
            if !room.parts.canvas.ui.inspecting { all.push(pill("box-ratio", piece.ratio.clone(), "", t!("Proporción"), cx, move |_, _| {
                let list: &[&'static str] = if video { &design::CLIPS } else { &design::RATIOS };
                list.iter().map(|r| { let r: &'static str = r; set(&at, &of, t!("Cambiar la proporción"), format!("{r}  {}", design::named(r)), ratio == r, move |p| p.shape(r)) }).collect()
            })); }
            if video {
                let flow = cost(room, piece).is_some();
                let quality = piece.quality.clone();
                let (now, at, of) = (piece.seconds, me.clone(), id.clone());
                all.push(pill("box-seconds", format!("{} s", piece.seconds), "", t!("Duración"), cx, move |_, _| design::SECONDS.iter().map(|n| { let n = *n; set(&at, &of, t!("Cambiar la duración"), tf!("{n} segundos", n = n), now == n, move |p| p.seconds = n).note(if flow { tf!("{n} créditos", n = bruh_core::flow::price(n as u32, quality.as_deref())) } else { String::new() }) }).collect()));
                let small = matches!(piece.quality.as_deref(), Some("360p" | "480p"));
                // The small one of Flow is another.
                let (low, long) = (if flow { "360p" } else { "480p" }, piece.seconds as u32);
                let (now, at, of) = (if small { low } else { "720p" }, me, id);
                all.push(pill("box-quality", now.into(), "", t!("Calidad"), cx, move |_, _| {
                    [("720p", t!("720p, para el vídeo final")), (low, if flow { t!("360p, más barato") } else { t!("480p, más rápido") })].into_iter().map(|(q, name)| set(&at, &of, t!("Cambiar la calidad"), name, now == q, move |p| p.quality = Some(q.into()))
                        .note(if flow { tf!("{n} créditos", n = bruh_core::flow::price(long, Some(q))) } else { String::new() })).collect()
                }));
            }
            all
        }
    }
}

/// Who takes part: one chip for each piece connected, and the button that connects another without leaving the box.
fn with(room: &mut Room, piece: &Piece, cx: &mut Context<Room>) -> Option<AnyElement> {
    let (p, l) = (paint(cx), Look::of(cx));
    let me = cx.entity().downgrade();
    let s = room.parts.canvas.studio.as_ref()?;
    let folder = bruh_core::board::store::folder(&s.home, &s.board.id);
    let cast = make::cast(&s.board, &piece.id);
    let others = s.board.pieces.iter().any(|x| s.board.allows(&x.id, &piece.id));
    let all = s.board.sources(&piece.id);
    if all.is_empty() && !others { return None; }
    let video = piece.kind == Kind::Video;
    let mut row = div().flex().flex_wrap().items_center().gap(px(6.0));
    // Alone it says what it is for; next to the ones connected its sign is enough.
    let alone = all.is_empty();
    for one in all {
        let part = cast.iter().find(|c| c.piece == one.id);
        let picture = if one.kind == Kind::Video { one.poster.as_ref() } else { one.file.as_ref() };
        let thumb = div().size(px(26.0)).flex_none().rounded(px(7.0)).overflow_hidden().flex().items_center().justify_center().bg(p.primary.opacity(0.06))
            .map(|d| match picture { Some(f) => d.child(img(crate::shown::at(folder.join(f), 26.0, 26.0)).size_full().object_fit(ObjectFit::Cover)), None => d.child(glyph(one.kind.symbol(), 14.0, l.soft)) });
        let role = part.filter(|_| video).and_then(|c| match (c.role, c.kind) { (Role::First, Kind::Video) => Some(t!("Antes")), (Role::Last, Kind::Video) => Some(t!("Después")), (Role::First, _) => Some(t!("Inicio")), (Role::Last, _) => Some(t!("Final")), _ => None });
        let name = part.map_or_else(|| if one.prompt.is_empty() { one.name.clone() } else { one.prompt.chars().take(24).collect() }, |c| c.name.clone());
        let face = div().h(px(34.0)).pl(px(4.0)).pr(px(9.0)).rounded(crate::look::corner::ROW).bg(p.primary.opacity(0.05)).flex().items_center().gap(px(6.0)).child(thumb)
            .child(div().max_w(px(104.0)).truncate().text_size(px(11.5)).font_weight(FontWeight::MEDIUM).child(name))
            .children(role.map(|r| div().text_size(px(10.5)).text_color(l.soft).child(r)));
        let (at, of, from) = (me.clone(), piece.id.clone(), one.id.clone());
        row = row.child(menu_button(SharedString::from(format!("box-part-{}", one.id)), t!("Nombrarlo, cambiar para qué sirve o quitarlo"), Edge::Leading, false, cx,
            move |_, cx| at.update(cx, |room, cx| menus::part(room, &of, &from, cx)).unwrap_or_default(), face));
    }
    if others {
        let of = piece.id.clone();
        row = row.child(menu_button("box-join", t!("Conectar otra pieza"), Edge::Leading, false, cx, move |_, cx| me.update(cx, |room, cx| menus::feeders(room, &of, cx)).unwrap_or_default(),
            div().h(px(26.0)).min_w(px(26.0)).when(alone, |d| d.px(px(9.0))).rounded(crate::look::corner::BUTTON).bg(p.primary.opacity(0.06)).flex().items_center().justify_center().gap(px(5.0)).text_size(px(11.5)).font_weight(FontWeight::MEDIUM)
                .child(glyph("link", 14.0, p.primary)).when(alone, |d| d.child(t!("Conectar")))));
    }
    Some(row.into_any_element())
}
/// What was asked for, with the way to change it where everything is written.
fn prompt(room: &mut Room, piece: &Piece, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    if piece.prompt.is_empty() { return None; }
    let of = piece.clone();
    let on = room.parts.canvas.ui.again.as_deref() == Some(&piece.id);
    Some(div().pl(px(4.0)).flex().items_start().gap(px(4.0))
        .child(div().flex_1().min_w_0().py(px(4.0)).text_size(px(12.5)).line_height(px(17.0)).line_clamp(2).text_ellipsis().when(on, |d| d.text_color(l.soft)).child(piece.prompt.replace('\n', " ")))
        .when(!on, |d| d.child(small("box-again", "pencil", t!("Cambiarlo en el chat"), Edge::Trailing, cx, cx.listener(move |room, _, window, cx| again(room, &of, window, cx))))).into_any_element())
}
/// A few scenes to begin with, while a clip says nothing.
fn ideas(room: &mut Room, piece: &Piece, cx: &mut Context<Room>) -> Option<AnyElement> {
    let fields = room.parts.canvas.ui.fields.as_ref()?;
    let into = if beside(room) { room.fields.text.clone() } else { fields.ask.clone() };
    if piece.kind != Kind::Video || !piece.empty() || !piece.detail.is_empty() || !fields.ask.read(cx).value().is_empty() || !into.read(cx).value().is_empty() { return None; }
    let p = paint(cx);
    let people = room.parts.canvas.studio.as_ref()?.board.sources(&piece.id).iter().filter(|x| x.kind == Kind::Character).count();
    // One that goes on from another keeps its scene: a drone at dawn would break it.
    let some: [&'static str; 3] = match people {
        _ if follows(room, &piece.id) => [t!("Sigue la acción sin cortes"), t!("La cámara se acerca despacio"), t!("Plano abierto del mismo lugar")],
        0 => [t!("Vuelo de dron al amanecer"), t!("Primer plano muy lento"), t!("Un día en time-lapse")],
        1 => [t!("Camina hacia la cámara"), t!("Mira a cámara y sonríe"), t!("Corre bajo la lluvia")],
        _ => [t!("Se encuentran y se saludan"), t!("Conversan paseando"), t!("Bailan juntos")],
    };
    // In one row that moves, faded where it goes on: the box stays small.
    let scroll = room.parts.canvas.ui.ideas.clone();
    Some(crate::frost::fade_sides(div().id("box-ideas").size_full().flex().items_center().gap(px(6.0)).overflow_x_scroll().track_scroll(&scroll).children(some.into_iter().enumerate().map(|(i, words)| {
        div().id(("box-idea", i)).flex_none().h(px(24.0)).px(px(9.0)).flex().items_center().rounded(crate::look::corner::BUTTON).bg(p.primary.opacity(0.06)).text_size(px(11.5)).whitespace_nowrap().cursor_pointer()
            .hover(move |s| s.bg(p.primary.opacity(0.11))).child(words)
            .on_click({ let into = into.clone(); cx.listener(move |_, _, window, cx| into.update(cx, |f, cx| { f.set_value(words, window, cx); f.focus(window, cx) })) })
    })), scroll).w_full().h(px(24.0)).flex_none().into_any_element())
}
/// The whole prompt a model wrote: two lines of it, or all to change it by hand.
fn detail(room: &mut Room, piece: &Piece, cx: &mut Context<Room>) -> Option<AnyElement> {
    if piece.detail.is_empty() && !room.parts.canvas.ui.detailed || !writes(room) { return None; }
    let (p, l) = (paint(cx), Look::of(cx));
    let (open, copied) = (room.parts.canvas.ui.detailed, room.parts.canvas.ui.copied);
    let words = piece.detail.clone();
    let head = div().flex().items_center().gap(px(2.0))
        .child(div().flex_1().min_w_0().truncate().text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(l.soft).child(t!("Prompt completo")))
        .child(small("detail-again", "arrow.clockwise", t!("Escribirlo de nuevo"), Edge::Center, cx, cx.listener(|room, _, window, cx| only_prompt(room, window, cx))))
        .child(small("detail-copy", if copied { "checkmark" } else { "doc.on.doc" }, if copied { t!("Copiado") } else { t!("Copiar") }, Edge::Center, cx, cx.listener(move |room, _, _, cx| {
            crate::shortcuts::copy(&words, cx);
            room.parts.canvas.ui.copied = true;
            cx.spawn(async move |this, cx| { cx.background_executor().timer(std::time::Duration::from_millis(1200)).await; let _ = this.update(cx, |room, cx| { room.parts.canvas.ui.copied = false; cx.notify(); }); }).detach();
            cx.notify();
        })))
        .child(small("detail-open", if open { "chevron.up" } else { "pencil" }, if open { t!("Plegar") } else { t!("Verlo entero y cambiarlo") }, Edge::Trailing, cx, cx.listener(|room, _, window, cx| {
            let open = !room.parts.canvas.ui.detailed;
            room.parts.canvas.ui.detailed = open;
            if let Some(f) = room.parts.canvas.ui.fields.as_ref().filter(|_| open).map(|f| f.detail.clone()) { f.update(cx, |f, cx| f.focus(window, cx)); }
            cx.notify();
        })));
    let body = if open {
        let field = &room.parts.canvas.ui.fields.as_ref()?.detail;
        div().mx(px(-4.0)).child(plain_area(field).text_size(px(12.0))).into_any_element()
    } else { div().text_size(px(12.0)).line_height(px(16.0)).line_clamp(2).text_ellipsis().text_color(p.primary.opacity(0.8)).child(piece.detail.replace('\n', " ")).into_any_element() };
    Some(div().flex().flex_col().gap(px(2.0)).pl(px(10.0)).pr(px(6.0)).pt(px(3.0)).pb(px(8.0)).rounded(px(11.0)).bg(p.primary.opacity(0.045)).child(head).child(div().pr(px(4.0)).child(body)).into_any_element())
}
/// Who writes the prompt, and who makes it with it.
fn who(room: &mut Room, piece: &Piece, cx: &mut Context<Room>) -> AnyElement {
    let (p, l) = (paint(cx), Look::of(cx));
    let kind = piece.kind;
    let writer = super::making::writer(room);
    let maker = super::making::maker(room, kind);
    let face = |label: &'static str, mark: Option<bruh_core::model::Client>, name: String| div().h(px(26.0)).px(px(9.0)).min_w_0().flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).bg(p.primary.opacity(0.06)).text_size(px(11.5)).whitespace_nowrap()
        .child(div().flex_none().text_color(l.soft).child(label))
        .children(mark.map(|c| svg().data(crate::speech::brand::drawing(c)).size(px(12.0)).flex_none().text_color(p.primary)))
        .child(div().min_w_0().max_w(px(104.0)).truncate().font_weight(FontWeight::MEDIUM).child(name))
        .child(glyph("chevron.down", 10.0, l.soft).bold(true));
    let (a, b) = (cx.entity().downgrade(), cx.entity().downgrade());
    let called = writer.as_ref().map_or(t!("Tal cual").to_owned(), |e| super::making::name(e, room.parts.clients.lists()));
    div().flex().flex_wrap().gap(px(6.0))
        .child(menu_button("box-writer", t!("Quién amplía lo que escribes"), Edge::Leading, false, cx, move |_, cx| a.update(cx, |room, cx| menus::writers(room, cx)).unwrap_or_default(), face(t!("Prompt"), writer.map(|e| e.client), called)))
        .child(menu_button("box-maker", if kind == Kind::Video { t!("Quién crea el vídeo") } else { t!("Quién crea la imagen") }, Edge::Leading, false, cx, move |_, cx| b.update(cx, |room, cx| menus::makers(room, kind, cx)).unwrap_or_default(),
            face(if kind == Kind::Video { t!("Vídeo") } else { t!("Imagen") }, maker.and_then(|m| match m { make::Maker::By(client) => Some(client), make::Maker::Flow => None }), maker.map_or(t!("Sin conectar"), make::Maker::name).into())))
        .into_any_element()
}
/// What can be done with several chosen, under them.
pub fn group(room: &mut Room, cx: &mut Context<Room>) -> Div {
    let (p, l) = (paint(cx), Look::of(cx));
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let (ids, together) = (s.many.clone(), menus::together(s));
    let mut row = floating(19.0, cx).flex().items_center().gap(px(4.0)).p(px(5.0)).occlude().whitespace_nowrap()
        .child(div().px(px(9.0)).text_size(px(12.0)).text_color(l.soft).child(tf!("{n} elegidas", n = ids.len())));
    for (i, (kind, title, icon)) in together.into_iter().enumerate() {
        let ids = ids.clone();
        row = row.child(hover(SharedString::from(format!("group-{i}")), if kind == Kind::Video { t!("Un vídeo donde salen todos") } else if kind == Kind::Image { t!("Una imagen donde salen todos") } else { t!("Uno detrás de otro") }, "", Edge::Center, cx,
            move |s| div().h(px(28.0 * s)).px(px(11.0 * s)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::BUTTON).map(|d| if i == 0 { d.bg(p.accent).text_color(white()) } else { d.bg(p.primary.opacity(0.06)) }).text_size(px(12.0 * s)).font_weight(FontWeight::MEDIUM)
                .child(glyph(icon.0, 14.0 * s, if i == 0 { white() } else { p.primary })).child(title))
            .click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.join(kind, &ids); } cx.notify(); })).done());
    }
    let row = row.child(small("group-erase", "trash", t!("Borrar"), Edge::Trailing, cx, cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.erase_all(&ids); } cx.notify(); })));
    div().flex().justify_center().child(row)
}

fn button(room: &mut Room, piece: Option<&Piece>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let p = paint(cx);
    let none = nothing(room, piece, cx);
    let capsule = move |words: String, fill: Hsla, s: f32| div().h(px(28.0 * s)).px(px(12.0 * s)).flex().items_center().rounded(crate::look::corner::BUTTON).bg(fill).text_color(white()).text_size(px(12.0 * s)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(words);
    if let Some(piece) = piece.filter(|p| p.kind == Kind::Film) {
        let id = piece.id.clone();
        return hover("box-send", t!("Ordenar, recortar y exportar el vídeo final"), "↩", Edge::Trailing, cx, move |s| capsule(t!("Editar").into(), p.accent, s))
            .click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.enter(&id); } cx.notify(); })).done().into_any_element();
    }
    if let Some(piece) = piece.filter(|p| p.made()) {
        // It takes a while, so it says what it does. With nobody to make it, the prompt is still worth it.
        let maker = super::making::maker(room, piece.kind);
        let (words, name): (String, String) = match maker {
            Some(make::Maker::Flow) if piece.kind == Kind::Video => (if piece.file.is_none() { t!("Crear") } else { t!("Otra versión") }.into(), tf!("Crear con Google Flow: hasta {n} créditos", n = bruh_core::flow::price(piece.seconds as u32, piece.quality.as_deref()))),
            Some(maker) => (if piece.file.is_none() { t!("Crear") } else { t!("Otra versión") }.into(), tf!("Crear con {maker}", maker = maker.name())),
            None => (t!("Escribir prompt").into(), t!("Conecta Grok en Ajustes para crear el vídeo").into()),
        };
        let fill = if none { p.primary.opacity(0.18) } else { p.accent };
        let mut b = hover("box-send", name, "↩", Edge::Trailing, cx, move |s| capsule(words, fill, s));
        if !none { b = b.click(cx.listener(move |room, _, window, cx| if maker.is_some() { send(room, window, cx) } else { only_prompt(room, window, cx) })); }
        return b.done().into_any_element();
    }
    let name: String = t!("Crear").into();
    let keys = if cfg!(windows) { t!("Intro") } else { "↩" };
    room.parts.canvas.ui.send.button(!none, false, name, keys, window, cx)
        // The keyboard stays in the field.
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .on_click(cx.listener(|room, _, window, cx| send(room, window, cx))).into_any_element()
}

/// An empty canvas says where it begins: in the chat. While something is on its way, what is being done.
pub fn welcome(room: &mut Room, size: (f32, f32), cx: &mut Context<Room>) -> AnyElement {
    let p = paint(cx);
    let aside = room.parts.canvas.ui.aside;
    let live = room.live();
    let ideas: [(&'static str, &'static str, &'static str); 3] = [
        (t!("Una web"), "app-window", t!("Diseña una página para una cafetería de barrio, con su carta, sus horarios y fotos propias")),
        (t!("Una app"), "smartphone", t!("Diseña tres pantallas de una app para seguir hábitos: inicio, detalle y progreso")),
        (t!("Una identidad"), "shapes", t!("Crea la identidad de una marca de té: paleta, tipografía, tono y una página que la enseñe"))];
    // Until the first piece, what it is doing now.
    let doing = room.chat.as_ref().and_then(|id| room.desk.read(|s| s.live.get(id).and_then(|l| l.steps.iter().rev().find(|s| s.running && !s.title.is_empty()).map(|s| s.title.clone()))));
    let (head, under): (AnyElement, SharedString) = if live { (t!("Bruh está preparando el diseño").into_any_element(), doing.map_or_else(|| t!("Aparecerá aquí mientras lo dibuja").into(), Into::into)) } else { (offer(room, cx), t!("Bruh investiga, lo dibuja aquí y crea sus imágenes y vídeos").into()) };
    let column = div().max_w_full().px(px(16.0)).flex().flex_col().items_center().gap(px(6.0)).text_center()
        .child(div().text_size(px(17.0)).line_height(px(22.0)).font_weight(FontWeight::SEMIBOLD).child(head))
        .child(div().text_size(px(13.0)).line_height(px(18.0)).text_color(p.soft).child(under))
        .when(!live, |d| d.child(div().pt(px(10.0)).flex().flex_wrap().justify_center().gap(px(8.0)).children(ideas.into_iter().map(|(name, icon, words)| {
            hover(SharedString::from(format!("starter-{icon}")), words, "", Edge::Center, cx, move |s| {
                div().h(px(28.0 * s)).px(px(11.0 * s)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::BUTTON).bg(p.primary.opacity(0.06)).whitespace_nowrap().text_size(px(12.0 * s)).font_weight(FontWeight::MEDIUM)
                    .child(glyph(icon, 14.0 * s, p.primary)).child(name)
            }).click(cx.listener(move |room, _, window, cx| { room.fields.write(words, window, cx); room.fields.text.update(cx, |f, cx| f.focus(window, cx)); cx.notify(); })).done()
        }))));
    div().absolute().left(px(aside)).w(px((size.0 - aside).max(1.0))).top_0().bottom(px(60.0)).flex().items_center().justify_center().child(come(if live { "canvas-welcome-live" } else { "canvas-welcome" }, 6.0, column, cx)).into_any_element()
}

/// How long each thing that can be asked for stays.
const OFFER: std::time::Duration = std::time::Duration::from_millis(2800);
/// What to do with an empty canvas, going through what can be asked for. Only while it is seen does something wait to change it.
fn offer(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let all = [t!("el diseño"), t!("la imagen"), t!("el vídeo"), t!("la web"), t!("la app"), t!("el personaje"), t!("el prototipo"), t!("la identidad")];
    let (at, waits) = &mut room.parts.canvas.ui.offer;
    let still = cx.reduce_motion();
    if still { (*at, *waits) = (0, None); }
    let now = all[*at % all.len()];
    if !still && waits.is_none() {
        *waits = Some(cx.spawn(async move |room, cx| {
            cx.background_executor().timer(OFFER).await;
            let _ = room.update(cx, |room, cx| {
                room.parts.canvas.ui.offer.1 = None;
                // Drawn again it waits again: out of sight, nothing does.
                crate::decode::from("canvas-offer", now);
                room.parts.canvas.ui.offer.0 += 1;
                cx.notify();
            });
        }));
    }
    // Each language has the word in its own place.
    let line = tf!("Pide {what} en el chat", what = "\u{0}");
    let (before, after) = line.split_once('\u{0}').unwrap_or((&line, ""));
    let side = |words: &str| div().flex_none().whitespace_nowrap().child(words.replace(' ', "\u{a0}"));
    div().flex().justify_center().child(side(before))
        .child(crate::decode::Word { id: "canvas-offer", new: now.replace(' ', "\u{a0}").into(), size: 17.0, weight: FontWeight::SEMIBOLD })
        .child(side(after)).into_any_element()
}

/// What the box becomes while the design is tried in its place (`LiveBox`).
pub fn live(room: &mut Room, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let l = Look::of(cx);
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let pick = s.pick.clone().unwrap_or_default();
    let mood = s.mood.clone();
    let piece = pick.piece.clone();
    let mut row = floating(19.0, cx).flex().items_center().gap(px(4.0)).p(px(5.0)).min_w(px(290.0)).occlude()
        .child(div().ml(px(9.0)).size(px(6.0)).flex_none().rounded_full().bg(p.primary))
        .child(div().ml(px(3.0)).text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(t!("Probando")));
    if pick.n.is_some() && !mood.is_empty() { row = row.child(div().max_w(px(130.0)).truncate().text_size(px(12.0)).text_color(l.soft).child(pick.name.clone())); }
    row = row.child(div().flex_1().min_w(px(8.0))).child(menus::mood_button(&piece, &mood, cx));
    let button = |id: &'static str, icon: &'static str, name: &'static str, cx: &App, run: Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>| {
        let ink = paint(cx).primary;
        hover(id, name, if id == "live-stop" { "esc" } else { "" }, Edge::Center, cx, move |s| div().size(px(28.0 * s)).flex().items_center().justify_center().child(glyph(icon, 16.0 * s, ink))).click(run).done()
    };
    let again = piece.clone();
    row = row.child(button("live-again", "arrow.counterclockwise", t!("Verlo desde el principio"), cx, Box::new(cx.listener(move |room, _, _, cx| super::open::try_here(room, &again, cx)))));
    let full = piece.clone();
    row = row.child(button("live-full", "maximize-2", t!("A su tamaño real"), cx, Box::new(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.enter(&full); } cx.notify(); }))));
    row = row.child(button("live-stop", "stop.fill", t!("Dejar de probarlo"), cx, Box::new(cx.listener(|room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.set_live(None); } cx.notify(); }))));
    div().flex().justify_center().child(row)
}
