//! What to do with the place or the piece selected (`CanvasBox.swift`), with the starters of an empty canvas and the little
//! bar of a design being tried.
use super::{header, menus, studio::Plan, view::{floating, hover, menu_button, paint, writing}, *};
use crate::{look::*, room::Room, speech::Edge, typing::{catalog, menu::Entry}};
use bruh_core::board::{Area, Kind, Piece, Role, design::{self, Format}, make};
use gpui_component::{ActiveTheme, Sizable, input::Textarea};

fn element(room: &Room) -> bool { room.parts.canvas.studio.as_ref().and_then(|s| s.pick.as_ref()).is_some_and(|p| p.n.is_some()) }
/// What the box is about: the place asked for, or the piece selected.
fn target(room: &Room) -> Option<(Option<String>, bool)> {
    let s = room.parts.canvas.studio.as_ref()?;
    if !s.ready || s.open.is_some() { return None; }
    if s.asked().is_some() { return Some((None, true)); }
    s.pick.as_ref().filter(|p| !s.busy(&p.piece) && s.board.piece(&p.piece).is_some() && s.live.as_deref() != Some(&p.piece)).map(|p| (Some(p.piece.clone()), false))
}
/// The piece of the box, none for a place.
pub fn subject(room: &Room) -> Option<Piece> {
    let s = room.parts.canvas.studio.as_ref()?;
    if s.asked().is_some() { return None; }
    s.picked().cloned()
}
fn hint(room: &Room, piece: Option<&Piece>) -> &'static str {
    let Some(piece) = piece else {
        if room.parts.canvas.studio.as_ref().and_then(|s| s.asked()).is_some_and(|p| p.kind != Kind::Page) { return t!("Describe la imagen"); }
        let empty = room.parts.canvas.studio.as_ref().is_some_and(|s| s.board.pieces.is_empty());
        return if empty { t!("Una página para una cafetería de barrio, con su carta y horarios") } else { t!("¿Qué debería ser?") };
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
        room.parts.canvas.ui.linking = false;
        room.parts.canvas.ui.naming = None;
        (room.parts.canvas.ui.detailed, room.parts.canvas.ui.copied) = (false, false);
        field.update(cx, |f, cx| f.set_value(words, window, cx));
        let had = ask.read(cx).focus_handle(cx).is_focused(window) || note.read(cx).focus_handle(cx).is_focused(window);
        // The arrows and the keys keep working on the canvas until the user writes. A question is answered at once.
        let take = match &now { Some((_, true)) => true, Some(_) => piece.as_ref().is_some_and(Piece::empty), None => false };
        match &piece {
            Some(p) if p.kind == Kind::Text => note.update(cx, |f, cx| { f.set_value(p.prompt.clone(), window, cx); if take { f.focus(window, cx) } }),
            other => {
                let start = other.as_ref().filter(|p| p.kind != Kind::Page).map(|p| p.prompt.clone()).unwrap_or_default();
                ask.update(cx, |f, cx| { if other.is_some() || !f.value().is_empty() && now.is_none() { f.set_value(start, window, cx); } if take { f.focus(window, cx) } });
            }
        }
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
    if let Some(s) = &mut room.parts.canvas.studio { s.only = true; }
    send(room, window, cx);
    if let Some(s) = room.parts.canvas.studio.as_mut().filter(|s| s.held.is_none()) { s.only = false; }
}
/// Puts «@name» where the user is writing.
pub fn mention(room: &mut Room, name: &str, window: &mut Window, cx: &mut Context<Room>) {
    let Some(ask) = room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone()) else { return };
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
    let page = piece.as_ref().map_or_else(|| room.parts.canvas.studio.as_ref().and_then(|s| s.asked()).is_none_or(|p| p.kind == Kind::Page), |p| p.kind == Kind::Page);
    if page && super::making::lacks_model(room) { cx.notify(); return; }
    if page { ask.update(cx, |f, cx| f.set_value("", window, cx)); }
    if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); }
    super::making::send(room, said, window, cx);
}

pub fn draw(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let p = paint(cx);
    let piece = subject(room);
    let s = room.parts.canvas.studio.as_ref().unwrap();
    let plan = s.asked();
    let refers = plan.is_some() || piece.as_ref().is_some_and(|p| matches!(p.kind, Kind::Page | Kind::Image | Kind::Character | Kind::Video));
    let wide = if plan.is_some() && s.board.pieces.is_empty() { 460.0 } else { 380.0 };
    // Its corners run parallel to the ones of the buttons in them, and the words keep clear of the curve.
    let mut card = writing(24.0, cx).id("canvas-box").w_full().max_w(px(wide)).flex().flex_col().gap(px(9.0)).p(px(11.0)).occlude();
    if let Some(piece) = &piece { card = card.child(div().pl(px(4.0)).child(top(room, piece, window, cx))); }
    if let Some(piece) = piece.as_ref().filter(|p| p.made()) { super::making::settle(room); card = card.children(with(room, piece, cx)); }
    let s = room.parts.canvas.studio.as_ref().unwrap();
    if refers && (!s.refs.is_empty() || room.parts.canvas.ui.linking) { card = card.child(super::refs::shelf(room, cx)); }
    let fields = room.parts.canvas.ui.fields.as_ref().unwrap();
    let text = piece.as_ref().is_some_and(|p| p.kind == Kind::Text);
    if piece.as_ref().is_none_or(|p| p.kind != Kind::Film) {
        let field = if text { &fields.note } else { &fields.ask };
        let me = cx.entity().downgrade();
        // The library's placeholder is cut in one line; Swift's wraps, so it is drawn here.
        let words = hint(room, piece.as_ref());
        let hinted = field.read(cx).value().is_empty().then(|| div().absolute().left(px(4.0)).right(px(4.0)).top(px(1.0)).line_height(px(16.0)).text_color(cx.theme().muted_foreground).child(words));
        // The field of the library has a margin of its own.
        card = card.child(div().relative().my(px(-2.0)).min_h(px(if plan.is_some() { 36.0 } else { 18.0 })).text_size(px(13.5)).children(hinted)
            // A pasted picture is a reference; the words stay with the field.
            .child(Textarea::new(field).xsmall().appearance(false).bordered(false).text_size(px(13.5)).on_paste(move |item, _, cx| me.update(cx, |room, cx| super::refs::take(room, item, cx)).unwrap_or_default())));
    }
    if let Some(piece) = piece.as_ref().filter(|p| p.made()) {
        card = card.children(ideas(room, piece, cx)).children(detail(room, piece, cx)).child(who(room, piece, cx));
    }
    // What is made has more to choose, and in a narrow canvas its button goes to a line of its own instead of out of the card.
    let made = piece.as_ref().is_some_and(|p| p.made());
    let mut row = div().flex().items_center().gap(px(6.0)).when(made, |d| d.flex_wrap());
    if refers { row = row.child(super::refs::attach(room, cx)); }
    row = row.children(tools(room, plan.as_ref(), piece.as_ref(), cx));
    let mut end = div().ml_auto().flex_none().flex().items_center().gap(px(6.0));
    if let Some(piece) = piece.as_ref().filter(|p| p.made() && p.detail.is_empty() && writes(room) && super::making::maker(room, p.kind).is_some()) {
        let _ = piece;
        end = end.child(small("box-only", "pencil", t!("Escribir solo el prompt"), Edge::Trailing, cx, cx.listener(|room, _, window, cx| only_prompt(room, window, cx))));
    }
    end = end.child(button(room, piece.as_ref(), cx));
    if !text { card = card.child(row.child(end)); }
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
                div().h(px(20.0)).px(px(7.0)).flex().items_center().gap(px(3.0)).rounded_full().bg(p.accent.opacity(0.12)).text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.accent)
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

/// A small capsule with a menu. A value that says itself (`16:9`, `6 s`) goes without an icon.
fn pill(id: &'static str, title: String, icon: &'static str, name: &'static str, cx: &App, entries: impl Fn(&mut Window, &mut App) -> Vec<Entry> + 'static) -> AnyElement {
    let p = paint(cx);
    menu_button(id, name, Edge::Leading, false, cx, entries, div().h(px(26.0)).px(px(8.0)).flex().items_center().gap(px(4.0)).rounded_full().bg(p.primary.opacity(0.06)).whitespace_nowrap()
        .when(!icon.is_empty(), |d| d.child(glyph(icon, 14.0, p.primary))).when(!title.is_empty(), |d| d.child(div().text_size(px(11.5)).font_weight(FontWeight::MEDIUM).child(title)))).into_any_element()
}
/// A row that changes the piece and draws again.
fn set(me: &WeakEntity<Room>, id: &str, what: &'static str, title: impl Into<SharedString>, on: bool, change: impl Fn(&mut Piece) + 'static) -> Entry {
    let (me, id) = (me.clone(), id.to_owned());
    Entry::row(title, move |_, cx| { let _ = me.update(cx, |room, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.update(&id, Some(what), |p| change(p)); } cx.notify(); }); }).on(on)
}
fn tools(room: &mut Room, plan: Option<&Plan>, piece: Option<&Piece>, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let l = Look::of(cx);
    let me = cx.entity().downgrade();
    if let Some(plan) = plan {
        // A picture asked for on an empty canvas is shaped once it is there.
        if plan.kind != Kind::Page { return vec![]; }
        let now = Format::of(plan.frame.2);
        // In a narrow panel its drawing says it alone.
        let short = room.parts.canvas.ui.across < 350.0;
        let formats = pill("box-format", if short { String::new() } else { now.name().into() }, now.symbol(), t!("Formato"), cx, move |_, _| Format::ALL.iter().map(|f| {
            let (me, f) = (me.clone(), *f);
            Entry::row(f.name(), move |_, cx| { let _ = me.update(cx, |room, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.shape(f); s.aim = None; } cx.notify(); }); }).on(f == now)
        }).collect());
        return vec![formats, model_button(room, cx)];
    }
    let Some(piece) = piece else { return vec![] };
    let id = piece.id.clone();
    match piece.kind {
        Kind::Page => vec![model_button(room, cx)],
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
        let face = div().h(px(34.0)).pl(px(4.0)).pr(px(9.0)).rounded(px(10.0)).bg(p.primary.opacity(0.05)).flex().items_center().gap(px(6.0)).child(thumb)
            .child(div().max_w(px(104.0)).truncate().text_size(px(11.5)).font_weight(FontWeight::MEDIUM).child(name))
            .children(role.map(|r| div().text_size(px(10.5)).text_color(l.soft).child(r)));
        let (at, of, from) = (me.clone(), piece.id.clone(), one.id.clone());
        row = row.child(menu_button(SharedString::from(format!("box-part-{}", one.id)), t!("Nombrarlo, cambiar para qué sirve o quitarlo"), Edge::Leading, false, cx,
            move |_, cx| at.update(cx, |room, cx| menus::part(room, &of, &from, cx)).unwrap_or_default(), face));
    }
    if others {
        let of = piece.id.clone();
        row = row.child(menu_button("box-join", t!("Conectar otra pieza"), Edge::Leading, false, cx, move |_, cx| me.update(cx, |room, cx| menus::feeders(room, &of, cx)).unwrap_or_default(),
            div().h(px(26.0)).min_w(px(26.0)).when(alone, |d| d.px(px(9.0))).rounded_full().bg(p.primary.opacity(0.06)).flex().items_center().justify_center().gap(px(5.0)).text_size(px(11.5)).font_weight(FontWeight::MEDIUM)
                .child(glyph("link", 14.0, p.primary)).when(alone, |d| d.child(t!("Conectar")))));
    }
    Some(row.into_any_element())
}
/// A few scenes to begin with, while a clip says nothing.
fn ideas(room: &mut Room, piece: &Piece, cx: &mut Context<Room>) -> Option<AnyElement> {
    let fields = room.parts.canvas.ui.fields.as_ref()?;
    if piece.kind != Kind::Video || !piece.empty() || !piece.detail.is_empty() || !fields.ask.read(cx).value().is_empty() { return None; }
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
        div().id(("box-idea", i)).flex_none().h(px(24.0)).px(px(9.0)).flex().items_center().rounded_full().bg(p.primary.opacity(0.06)).text_size(px(11.5)).whitespace_nowrap().cursor_pointer()
            .hover(move |s| s.bg(p.primary.opacity(0.11))).child(words)
            .on_click(cx.listener(move |room, _, window, cx| if let Some(ask) = room.parts.canvas.ui.fields.as_ref().map(|f| f.ask.clone()) { ask.update(cx, |f, cx| { f.set_value(words, window, cx); f.focus(window, cx) }); }))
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
        div().mx(px(-4.0)).child(Textarea::new(field).xsmall().appearance(false).bordered(false).text_size(px(12.0))).into_any_element()
    } else { div().text_size(px(12.0)).line_height(px(16.0)).line_clamp(2).text_ellipsis().text_color(p.primary.opacity(0.8)).child(piece.detail.replace('\n', " ")).into_any_element() };
    Some(div().flex().flex_col().gap(px(2.0)).pl(px(10.0)).pr(px(6.0)).pt(px(3.0)).pb(px(8.0)).rounded(px(11.0)).bg(p.primary.opacity(0.045)).child(head).child(div().pr(px(4.0)).child(body)).into_any_element())
}
/// Who writes the prompt, and who makes it with it.
fn who(room: &mut Room, piece: &Piece, cx: &mut Context<Room>) -> AnyElement {
    let (p, l) = (paint(cx), Look::of(cx));
    let kind = piece.kind;
    let writer = super::making::writer(room);
    let maker = super::making::maker(room, kind);
    let face = |label: &'static str, mark: Option<bruh_core::model::Client>, name: String| div().h(px(26.0)).px(px(9.0)).min_w_0().flex().items_center().gap(px(5.0)).rounded_full().bg(p.primary.opacity(0.06)).text_size(px(11.5)).whitespace_nowrap()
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
            move |s| div().h(px(28.0 * s)).px(px(11.0 * s)).flex().items_center().gap(px(6.0)).rounded_full().map(|d| if i == 0 { d.bg(p.accent).text_color(white()) } else { d.bg(p.primary.opacity(0.06)) }).text_size(px(12.0 * s)).font_weight(FontWeight::MEDIUM)
                .child(glyph(icon.0, 14.0 * s, if i == 0 { white() } else { p.primary })).child(title))
            .click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.join(kind, &ids); } cx.notify(); })).done());
    }
    let row = row.child(small("group-erase", "trash", t!("Borrar"), Edge::Trailing, cx, cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.erase_all(&ids); } cx.notify(); })));
    div().flex().justify_center().child(row)
}

/// The one selector of models of the box.
fn model_button(room: &mut Room, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let p = paint(cx);
    // The name gives way, so the button to send always fits.
    let space = room.parts.canvas.ui.across;
    let (narrow, most) = (space < 350.0, (space.min(484.0) - 24.0 - if space < 350.0 { 190.0 } else { 262.0 }).max(44.0));
    super::making::settle(room);
    let picked = room.parts.canvas.studio.as_ref().unwrap().engines.clone();
    let lists = room.parts.clients.lists().clone();
    let called = |e: &bruh_core::model::Engine| super::making::name(e, &lists);
    let name = match picked.as_slice() {
        [] => t!("Elegir modelo").to_owned(),
        [one] => tf!("{model} · Cambia o compara modelos", model = format!("{}{}", called(one), if one.effort.is_empty() { String::new() } else { format!(" · {}", catalog::label(&one.effort)) })),
        many => tf!("Comparando: {models}", models = many.iter().map(called).collect::<Vec<_>>().join(", ")),
    };
    let mark = |e: &bruh_core::model::Engine, size: f32, ink: Hsla| svg().data(crate::speech::brand::drawing(e.client)).size(px(size)).flex_none().text_color(ink);
    let mut face = div().h(px(26.0)).px(px(8.0)).flex().items_center().gap(px(5.0)).rounded_full().bg(p.primary.opacity(if crate::typing::menu::is_open(cx) { 0.13 } else { 0.06 }))
        .text_size(px(11.5)).font_weight(FontWeight::MEDIUM).min_w_0().whitespace_nowrap();
    match picked.as_slice() {
        [] => face = face.child(crate::speech::brand::logo(None, 13.0)).child(t!("Modelo")),
        [one] => {
            face = face.child(mark(one, 13.0, p.primary)).child(div().min_w_0().max_w(px(most)).truncate().child(called(one)));
            if !one.effort.is_empty() && !narrow { face = face.child(div().text_color(l.soft).child(catalog::label(&one.effort).to_owned())); }
        }
        many => face = face.child(div().flex().gap(px(2.0)).children(many.iter().take(3).map(|e| mark(e, 10.0, p.primary)))).child(tf!("{n} modelos", n = many.len())),
    }
    face = face.child(glyph("chevron.up", 10.0, l.soft).bold(true));
    let me = cx.entity().downgrade();
    let tip_id = "box-model";
    div().min_w_0().flex_shrink(1.0).child(menu_button(tip_id, name, Edge::Leading, false, cx, move |_, cx| me.update(cx, |room, cx| menus::models(room, cx)).unwrap_or_default(), face)).into_any_element()
}

fn button(room: &mut Room, piece: Option<&Piece>, cx: &mut Context<Room>) -> AnyElement {
    let p = paint(cx);
    let l = Look::of(cx);
    let none = nothing(room, piece, cx);
    let engines = room.parts.canvas.studio.as_ref().unwrap().engines.len();
    let capsule = move |words: String, fill: Hsla, s: f32| div().h(px(28.0 * s)).px(px(12.0 * s)).flex().items_center().rounded_full().bg(fill).text_color(white()).text_size(px(12.0 * s)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap().child(words);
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
    let creates = piece.is_none() && room.parts.canvas.studio.as_ref().and_then(|s| s.asked()).is_some_and(|p| p.kind != Kind::Page);
    let name = if creates { t!("Crear").to_owned() } else if piece.is_some_and(|p| !p.html.is_empty()) { t!("Cambiar").to_owned() } else if engines > 1 { tf!("Diseñar {n} versiones", n = engines) } else { t!("Diseñar").into() };
    let (fill, ink) = (p.primary.opacity(if none { 0.1 } else { 1.0 }), if none { l.soft } else { p.ground });
    let mut b = hover("box-send", name, "↩", Edge::Trailing, cx, move |s| div().size(px(28.0 * s)).flex().items_center().justify_center().rounded_full().bg(fill).child(glyph("arrow.up", 18.0 * s, ink).bold(true)));
    if !none { b = b.click(cx.listener(|room, _, window, cx| send(room, window, cx))); }
    b.done().into_any_element()
}

/// What else can be started from on an empty canvas, under the box where a text starts it: each workshop offers its own.
pub fn starters(room: &mut Room, wide: f32, cx: &mut Context<Room>) -> AnyElement {
    let p = paint(cx);
    let design = room.parts.canvas.studio.as_ref().is_none_or(|s| s.board.area() == Area::Design);
    let list: [(&'static str, &'static str, &'static str, Kind, Format); 3] = if design {
        [(t!("Móvil"), "smartphone", t!("Empezar por una pantalla de móvil"), Kind::Page, Format::Phone),
            (t!("Componente"), "square.on.square.dashed", t!("Empezar por un componente suelto"), Kind::Page, Format::Component),
            (t!("Nota"), "text-align-start", t!("Una idea o un guion para conectar con lo demás"), Kind::Text, Format::Page)]
    } else {
        [(t!("Vídeo"), "film", t!("Empezar por un vídeo"), Kind::Video, Format::Page),
            (t!("Personaje"), "square-user", t!("Su hoja, para usarlo en otras imágenes y vídeos"), Kind::Character, Format::Page),
            (t!("Nota"), "text-align-start", t!("Una idea o un guion para conectar con lo demás"), Kind::Text, Format::Page)]
    };
    let all = list.into_iter().map(|(words, icon, name, kind, format)| {
        hover(SharedString::from(format!("starter-{icon}")), name, "", Edge::Center, cx, move |s| {
            div().h(px(28.0 * s)).px(px(11.0 * s)).flex().items_center().gap(px(6.0)).rounded_full().bg(p.primary.opacity(0.06)).whitespace_nowrap().text_size(px(12.0 * s)).font_weight(FontWeight::MEDIUM)
                .child(glyph(icon, 14.0 * s, p.primary)).child(words)
        }).click(cx.listener(move |room, _, _, cx| { if let Some(s) = &mut room.parts.canvas.studio { s.add(kind, format, None, None); } cx.notify(); })).done().into_any_element()
    });
    div().w(px(wide)).flex().flex_wrap().justify_center().gap(px(8.0)).children(all).into_any_element()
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
