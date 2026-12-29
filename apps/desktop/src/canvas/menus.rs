//! The menus of the canvas, with the rows of `Atelier+Menus.swift`, in Bruh's own menu.
use super::{studio::Pick, view::{menu_button, paint}, *};
use crate::{room::Room, speech::Edge, typing::{catalog, menu::Entry}};
use bruh_core::{board::{Area, Kind, When, How, arrange::Step, design::Format}, model::{Engine, now}};

/// A row that does something with the window.
fn row(me: &WeakEntity<Room>, title: impl Into<SharedString>, run: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> Entry {
    let me = me.clone();
    Entry::row(title, move |window, cx| { let _ = me.update(cx, |room, cx| { run(room, window, cx); cx.notify(); }); })
}
/// A row that changes what is on the canvas.
fn change(me: &WeakEntity<Room>, title: impl Into<SharedString>, run: impl Fn(&mut super::Studio) + 'static) -> Entry {
    row(me, title, move |room, _, _| { if let Some(s) = &mut room.parts.canvas.studio { run(s); } })
}

/// What can be added, or what can grow out of a piece.
pub fn offers(room: &mut Room, from: Option<&str>, at: Option<(f64, f64)>, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let source = from.and_then(|f| room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(f))).map(|p| p.kind);
    let add = |title: &str, icon: (&str, &str), kind: Kind, format: Format| {
        let from = from.map(str::to_owned);
        change(&me, title.to_owned(), move |s| s.add(kind, format, at, from.as_deref())).sf(icon.0, icon.1)
    };
    // On empty ground each workshop offers its own; growing out of a piece, all it can become.
    let area = room.parts.canvas.studio.as_ref().map_or(Area::Design, |s| s.board.area());
    let (design, media) = (from.is_some() || area == Area::Design, from.is_some() || area == Area::Media);
    // Only what could be joined to the piece it grows from is offered.
    let may = |kind: Kind| source.is_none_or(|s| bruh_core::board::feeds(s, kind));
    let pages = |all: &mut Vec<Entry>| {
        if !may(Kind::Page) || !design { return; }
        all.push(Entry::header(t!("Diseñar")));
        for f in Format::ALL { all.push(add(f.name(), match f { Format::Page => ("macwindow", "app-window"), Format::Phone => ("iphone", "smartphone"), Format::Component => ("square.on.square.dashed", "square-dashed") }, Kind::Page, f)); }
    };
    let mut all = vec![];
    match source {
        Some(Kind::Video) => {
            all.push(Entry::header(t!("Con este vídeo")));
            all.push(add(t!("Continuarlo en otro"), ("arrow.right.to.line", "arrow-right-to-line"), Kind::Video, Format::Page));
            all.push(add(t!("Montarlo con los demás"), ("film.stack", "layers"), Kind::Film, Format::Page));
        }
        _ => {
            pages(&mut all);
            let made: Vec<_> = [(t!("Imagen"), ("photo", "image"), Kind::Image), (t!("Personaje"), ("person.crop.square", "square-user"), Kind::Character), (t!("Vídeo"), ("film", "film"), Kind::Video)].into_iter().filter(|m| media && may(m.2)).collect();
            if !made.is_empty() { all.push(Entry::header(t!("Generar"))); }
            for (title, icon, kind) in made { all.push(add(title, icon, kind, Format::Page)); }
        }
    }
    if from.is_none() {
        if media { all.push(add(t!("Montaje de vídeo"), ("film.stack", "layers"), Kind::Film, Format::Page)); }
        all.push(Entry::line());
        all.push(add(t!("Nota"), ("text.alignleft", "text-align-start"), Kind::Text, Format::Page));
        all.push(row(&me, t!("Traer un archivo…"), |room, _, cx| super::refs::pick_files(room, cx)).sf("doc.badge.plus", "file-plus"));
    }
    all
}

/// What can be done with several at once: with nothing made it is only what they can become together.
pub fn group(room: &mut Room, only: Option<()>, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let ids = s.many.clone();
    let mut all: Vec<Entry> = together(s).into_iter().map(|(kind, title, icon)| { let ids = ids.clone(); change(&me, title, move |s| s.join(kind, &ids)).sf(icon.0, icon.1) }).collect();
    if only.is_some() { return all; }
    if !all.is_empty() { all.push(Entry::line()); }
    all.push(change(&me, tf!("Borrar {n} piezas", n = ids.len()), move |s| s.erase_all(&ids)).sf("trash", "trash"));
    all
}
/// What those chosen can be joined in.
pub fn together(s: &super::Studio) -> Vec<(Kind, &'static str, (&'static str, &'static str))> {
    let kinds: Vec<Kind> = s.many.iter().filter_map(|id| s.board.piece(id)).map(|p| p.kind).collect();
    let all = [(Kind::Video, t!("Vídeo con ellos"), ("film", "film")), (Kind::Image, t!("Imagen con ellos"), ("photo", "image")), (Kind::Film, t!("Montaje"), ("film.stack", "layers"))];
    all.into_iter().filter(|(kind, ..)| {
        let films = kinds.iter().any(|k| *k == Kind::Video);
        kinds.iter().filter(|k| bruh_core::board::feeds(**k, *kind)).count() > 1 && (*kind == Kind::Film) == films
    }).collect()
}
/// What else on the canvas can go into a piece that is made.
pub fn feeders(room: &mut Room, id: &str, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let mut all = vec![];
    for kind in [Kind::Character, Kind::Image, Kind::Video, Kind::Text] {
        let of: Vec<_> = s.board.pieces.iter().filter(|p| p.kind == kind && s.board.allows(&p.id, id)).collect();
        if of.is_empty() { continue; }
        all.push(Entry::header(match kind { Kind::Character => t!("Personajes"), Kind::Image => t!("Imágenes"), Kind::Video => t!("Vídeos"), _ => t!("Notas") }));
        for p in of.into_iter().take(12) {
            let (from, to) = (p.id.clone(), id.to_owned());
            let name = if kind == Kind::Text && !p.prompt.is_empty() { p.prompt.chars().take(34).collect() } else { p.name.clone() };
            all.push(change(&me, name, move |s| s.link(&from, &to)).sf(kind.symbol(), match kind { Kind::Character => "square-user", Kind::Image => "image", Kind::Video => "film", _ => "text-align-start" }));
        }
    }
    if all.is_empty() { all.push(Entry::header(t!("No hay nada más que conectar"))); }
    all
}
/// What one of those connected is for, and how to name it.
pub fn part(room: &mut Room, id: &str, from: &str, cx: &mut Context<Room>) -> Vec<Entry> {
    use bruh_core::board::{Role, make};
    let me = cx.entity().downgrade();
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let video = s.board.piece(id).is_some_and(|p| p.kind == Kind::Video);
    let cast = make::cast(&s.board, id);
    let mut all = vec![];
    if let Some(c) = cast.iter().find(|c| c.piece == from) {
        let name = c.name.clone();
        all.push(row(&me, tf!("Nombrar a @{name}", name = name), move |room, window, cx| super::composer::mention(room, &name, window, cx)).icon("at-sign"));
        if video {
            all.push(Entry::header(t!("En el vídeo es")));
            let titles = if c.kind == Kind::Video { [t!("Lo de antes: sigue donde acaba"), t!("Lo de después: llega a su inicio"), t!("Referencia")] } else { [t!("Primer fotograma"), t!("Último fotograma"), t!("Referencia")] };
            for (role, title) in [Role::First, Role::Last, Role::Look].into_iter().zip(titles) {
                let (from, to) = (from.to_owned(), id.to_owned());
                all.push(change(&me, title, move |s| s.edit(t!("Cambiar para qué sirve"), |b| {
                    for w in b.links.iter_mut().filter(|w| w.to == to) {
                        if w.from == from { w.role = role } else if role != Role::Look && w.role == role { w.role = Role::Auto }
                    }
                })).on(c.role == role));
            }
        }
        all.push(Entry::line());
    }
    let (from, to) = (from.to_owned(), id.to_owned());
    all.push(change(&me, t!("Desconectar"), move |s| s.edit(t!("Desconectar"), |b| b.links.retain(|w| !(w.from == from && w.to == to)))).sf("xmark", "x"));
    all
}
/// Who writes the whole prompt out of a few words, or nobody.
pub fn writers(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let now = super::making::writer(room);
    let lists = room.parts.clients.lists().clone();
    let mut all = vec![row(&me, t!("Tal cual lo escribo"), |room, _, _| room.body.prefs.set("canvas.writes", false)).note(t!("Sin ampliarlo antes")).on(now.is_none())];
    let mut family = None;
    for (client, model) in catalog::offered(&lists, &room.parts.clients.missing) {
        if !super::making::installed(client) { continue; }
        if family != Some(client) { family = Some(client); all.push(Entry::header(catalog::title(client))); }
        // To write a paragraph it does not have to think long.
        let engine = catalog::choose(client, &model, &Engine::new(client, "", "low"));
        let on = now.as_ref().is_some_and(|e| e.client == client && e.model == model.id);
        all.push(row(&me, catalog::short(&model.id, client, &lists), move |room, _, _| { room.body.prefs.set("canvas.writes", true); room.body.prefs.set("canvas.writer", &engine); }).on(on));
    }
    all
}
/// Who makes the picture or the clip.
pub fn makers(room: &mut Room, kind: Kind, cx: &mut Context<Room>) -> Vec<Entry> {
    use bruh_core::board::make;
    let me = cx.entity().downgrade();
    let now = super::making::maker(room, kind);
    let key = super::making::key(kind);
    make::makers(kind).iter().map(|&maker| {
        let make::Maker::By(client) = maker else {
            let there = super::making::flows(room);
            let cost = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&s.pick.as_ref()?.piece)).filter(|p| p.kind == Kind::Video).map(|p| bruh_core::flow::price(p.seconds as u32, p.quality.as_deref()));
            let note = match cost { _ if !there => t!("Actívalo en Ajustes → Conectores").to_owned(), Some(n) => tf!("Hasta {n} créditos tuyos", n = n), None => t!("Sin gastar créditos").into() };
            return row(&me, maker.name(), move |room, _, _| room.body.prefs.set(key, make::FLOW)).note(note).on(now == Some(maker)).enabled(there);
        };
        let there = super::making::installed(client);
        row(&me, make::maker(client), move |room, _, _| room.body.prefs.set(key, client)).note(if there { tf!("Con tu {program}", program = client.brand()) } else { tf!("Conecta {program} en Ajustes", program = client.brand()) }).on(now == Some(maker)).enabled(there)
    }).collect()
}

/// Everything that can be done with a piece.
pub fn actions(room: &mut Room, id: &str, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let Some(piece) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)).cloned() else { return vec![] };
    let of = |run: fn(&mut Room, &str, &mut Window, &mut Context<Room>)| { let id = piece.id.clone(); move |room: &mut Room, w: &mut Window, cx: &mut Context<Room>| run(room, &id, w, cx) };
    let mut all = vec![];
    if !piece.empty() {
        if piece.kind == Kind::Page {
            all.push(row(&me, t!("Probarlo aquí"), of(|room, id, _, cx| super::open::try_here(room, id, cx))));
        }
        if !matches!(piece.kind, Kind::Text) {
            all.push(row(&me, t!("Abrir"), of(|room, id, _, _| if let Some(s) = &mut room.parts.canvas.studio { s.enter(id) })));
        }
        if piece.kind == Kind::Page {
            all.push(row(&me, t!("Exportar HTML…"), of(|room, id, _, cx| super::open::export_html(room, id, cx))));
            all.push(row(&me, t!("Exportar TypeScript…"), of(|room, id, _, cx| super::open::export_typescript(room, id, cx))));
            all.push(row(&me, t!("Exportar Swift…"), of(|room, id, _, cx| super::making::turn_swift(room, id, cx))));
            all.push(row(&me, t!("Abrir en el navegador"), of(|room, id, window, cx| super::open::in_browser(room, id, window, cx))));
        } else if piece.file.is_some() {
            all.push(row(&me, if cfg!(target_os = "macos") { t!("Mostrar en Finder") } else { t!("Mostrar en el Explorador") }, of(|room, id, _, cx| super::open::reveal(room, id, cx))));
        }
        if !matches!(piece.kind, Kind::Film | Kind::Text) { all.push(row(&me, t!("Usar en el chat"), of(|room, id, window, cx| super::open::to_chat(room, id, window, cx)))); }
        all.push(Entry::line());
    }
    if piece.versions.len() > 1 {
        let children = versions(room, id, cx);
        all.push(Entry::more(t!("Versiones"), children));
        all.push(Entry::line());
    }
    let id = piece.id.clone();
    let one = |id: &str| vec![id.to_owned()];
    all.push(row(&me, t!("Copiar"), |room, _, cx| { super::clipboard::copy(room, cx); }));
    all.push(change(&me, t!("Duplicar"), { let id = id.clone(); move |s| s.copy(&id) }));
    all.push(change(&me, t!("Traer al frente"), |s| s.restack(Step::Front)));
    all.push(change(&me, t!("Enviar al fondo"), |s| s.restack(Step::Back)));
    let (hidden, locked) = (piece.hidden, piece.locked);
    all.push(change(&me, if hidden { t!("Mostrar") } else { t!("Ocultar") }, { let ids = one(&id); move |s| s.hide(&ids, !hidden) }));
    all.push(change(&me, if locked { t!("Desbloquear") } else { t!("Bloquear") }, { let ids = one(&id); move |s| s.lock(&ids, !locked) }));
    all.push(change(&me, t!("Borrar"), move |s| s.erase(&id)).enabled(!locked));
    all
}

/// The canvases there are.
pub fn boards(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let (mine, used, area) = (s.board.id.clone(), !s.board.pieces.is_empty(), s.board.area());
    let project = super::project(room);
    let folder = |p: &str| p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(p).to_owned();
    let mut all = vec![row(&me, t!("Lienzo libre"), |room, _, _| if let Some(s) = &mut room.parts.canvas.studio { s.fresh(None) }).sf("plus", "plus").enabled(used)];
    if let Some(place) = project.clone() {
        all.push(row(&me, tf!("Lienzo de {name}", name = folder(&place)), move |room, _, _| if let Some(s) = &mut room.parts.canvas.studio { s.fresh(Some(place.clone())) }).sf("folder.badge.plus", "folder-plus").enabled(used));
    }
    let others: Vec<_> = room.parts.canvas.cards.iter().filter(|c| c.id != mine && c.area == area).take(8).cloned().collect();
    if !others.is_empty() {
        all.push(Entry::header(t!("Recientes")));
        for card in others {
            let note = format!("{} · {}", card.project.as_deref().map_or(t!("Sin proyecto").into(), folder), crate::sides::list::ago(card.updated, now()));
            let id = card.id.clone();
            all.push(row(&me, card.title.clone(), move |room, _, cx| super::switch(room, &id, cx)).sf("square.on.circle", "shapes").note(note));
        }
    }
    all.push(Entry::line());
    all.push(row(&me, t!("Cambiar nombre"), super::name_here).sf("pencil", "pencil").enabled(used));
    all.push(row(&me, t!("Mover este a la papelera"), move |room, _, cx| super::throw_away(room, &mine, cx)).sf("trash", "trash").enabled(used));
    all
}

/// Which project the canvas belongs to.
pub fn places(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let now = s.board.project.clone();
    let folder = |p: &str| p.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(p).to_owned();
    let put = |title: String, to: Option<String>, what: String| change(&me, title, move |s| { let to = to.clone(); s.freed = to.is_none(); s.edit(&what, |b| b.project = to) });
    let mut all = vec![put(now.as_deref().map_or(t!("Libre, sin proyecto").into(), |p| tf!("Desvincular de {name}", name = folder(p))), None, t!("Dejarlo libre").into()).sf("circle.dashed", "circle-dashed").on(now.is_none())];
    let projects: Vec<String> = room.desk.read(|s| s.prefs.projects.iter().take(14).cloned().collect());
    if !projects.is_empty() {
        all.push(Entry::header(t!("Del proyecto")));
        for path in projects {
            let name = folder(&path);
            let on = now.as_ref() == Some(&path);
            all.push(put(name.clone(), Some(path), tf!("Asociar a {name}", name = name)).sf("folder", "folder").on(on));
        }
    }
    all
}

/// The states a piece has had.
pub fn versions(room: &mut Room, id: &str, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let Some(piece) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(id)) else { return vec![] };
    let current = piece.number();
    let clock = now();
    let mut all = vec![Entry::header(t!("Volver a"))];
    for v in piece.versions.iter().rev() {
        let said = if v.said.is_empty() { t!("Cambio").to_owned() } else if v.said == "El modelo del chat" { t!("El modelo del chat").to_owned() } else if v.said.chars().count() > 40 { v.said.chars().take(40).collect::<String>() + "…" } else { v.said.clone() };
        let (id, n) = (piece.id.clone(), v.n);
        all.push(change(&me, format!("v{}  ·  {said}", v.n), move |s| s.show(&id, n)).on(v.n == current).note(crate::sides::list::ago(v.date, clock)));
    }
    let numbers: Vec<u32> = piece.versions.iter().map(|v| v.n).collect();
    let others: Vec<u32> = numbers.iter().copied().filter(|n| *n != current).collect();
    let spread = |title: &str, list: Vec<u32>, below: bool| { let id = piece.id.clone(); change(&me, title.to_owned(), move |s| s.spread(&id, &list, below)) };
    if !others.is_empty() {
        all.push(Entry::header(t!("Comparar")));
        let each = |below: bool| others.iter().rev().map(|&n| spread(&format!("v{n}"), vec![n], below)).collect::<Vec<_>>();
        all.push(Entry::more(t!("Sacar una al lado"), each(false)).sf("rectangle.righthalf.inset.filled.arrow.right", "panel-right"));
        all.push(Entry::more(t!("Sacar una debajo"), each(true)).sf("rectangle.bottomhalf.inset.filled", "panel-bottom"));
        all.push(spread(t!("Ver todas en fila"), others, false).sf("rectangle.split.3x1", "columns-3"));
    }
    all
}

/// Where this screen, or an element of it, leads to.
pub fn leads(room: &mut Room, id: &str, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let pick = s.pick.clone().filter(|p| p.piece == id).unwrap_or_else(|| Pick::of(id));
    let hop = s.hop(&pick).cloned();
    let pages: Vec<(String, String)> = s.board.pieces.iter().filter(|p| p.kind == Kind::Page && p.id != id && !p.html.is_empty()).take(14).map(|p| (p.id.clone(), p.name.clone())).collect();
    if pages.is_empty() { return vec![Entry::header(t!("Añade otra pantalla para enlazarla"))]; }
    let mut all = vec![Entry::header(if pick.n.is_none() { t!("Desde toda la pantalla, ir a") } else { t!("Desde aquí, ir a") })];
    for (to, name) in pages {
        let on = hop.as_ref().is_some_and(|h| h.to == to);
        let pick = pick.clone();
        all.push(row(&me, name, move |room, _, cx| super::shot::lead(room, &pick, &to, cx)).icon("app-window").on(on));
    }
    if let Some(hop) = hop {
        all.push(Entry::line());
        for when in When::ALL {
            let (id, after) = (hop.id.clone(), if when == When::Wait { 1.5 } else { hop.after });
            all.push(change(&me, when.title(), move |s| s.change_hop(&id, |h| { h.when = when; h.after = after; })).on(hop.when == when));
        }
        let hows = How::ALL.iter().map(|how| { let (id, how) = (hop.id.clone(), *how); change(&me, how.title(), move |s| s.change_hop(&id, |h| h.how = how)).on(hop.how == how) }).collect();
        all.push(Entry::more(tf!("Transición: {how}", how = bruh_lang::tr(hop.how.title())), hows).sf("arrow.left.arrow.right", "arrow-left-right"));
        let id = hop.id.clone();
        all.push(change(&me, t!("Quitar el enlace"), move |s| s.cut_hop(&id)).sf("trash", "trash"));
    }
    all
}

const MOODS: [(&str, &str, (&str, &str)); 5] = [("", mark!("Normal"), ("circle", "circle")), ("hover", mark!("Con el puntero encima"), ("cursorarrow.rays", "square-mouse-pointer")), ("active", mark!("Pulsado"), ("hand.tap", "pointer")), ("focus", mark!("Con foco"), ("viewfinder", "scan")), ("disabled", mark!("Desactivado"), ("nosign", "ban"))];
/// The states a button of a design can be held in to look at it.
pub fn moods(me: WeakEntity<Room>, piece: Option<String>, now: &str, _: &mut App) -> Vec<Entry> {
    MOODS.iter().map(|(key, name, icon)| {
        let (key, piece) = (*key, piece.clone());
        row(&me, bruh_lang::tr(*name), move |room, _, cx| { if let Some(id) = &piece { super::open::mood(room, id, key, cx) } }).sf(icon.0, icon.1).on(key == now)
    }).collect()
}
pub fn mood_button(piece: &str, now: &str, cx: &mut Context<Room>) -> impl IntoElement + use<> {
    let me = cx.entity().downgrade();
    let p = paint(cx);
    let name = MOODS.iter().find(|m| m.0 == now && !now.is_empty()).map_or(t!("Estados"), |m| bruh_lang::tr(m.1));
    let (piece, now) = (piece.to_owned(), now.to_owned());
    menu_button("live-moods", t!("Ver sus estados"), Edge::Center, false, cx, move |_, cx| moods(me.clone(), Some(piece.clone()), &now, cx),
        div().h(px(28.0)).px(px(9.0)).flex().items_center().gap(px(5.0)).text_size(px(12.0)).font_weight(FontWeight::MEDIUM).whitespace_nowrap()
            .child(crate::look::glyph("cursorarrow.rays", 14.0, p.primary)).child(name))
}

/// What can be gone back to.
pub fn history(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    if s.history.past.is_empty() { return vec![Entry::header(t!("Sin cambios todavía"))]; }
    let count = s.history.past.len();
    let mut all = vec![Entry::header(t!("Volver a antes de…"))];
    for (i, moment) in s.history.past.iter().enumerate().skip(count.saturating_sub(14)).rev() {
        let at = chrono::DateTime::from_timestamp(moment.date as i64, 0).map(|d| d.with_timezone(&chrono::Local).format("%H:%M").to_string()).unwrap_or_default();
        all.push(change(&me, format!("{}  ·  {at}", moment.what), move |s| s.back(i)));
    }
    all
}

/// The models that can draw: choosing one leaves it alone; the others are added from «Comparar».
pub fn models(room: &mut Room, cx: &mut Context<Room>) -> Vec<Entry> {
    let me = cx.entity().downgrade();
    super::making::settle(room);
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let chosen = s.engines.clone();
    let lists = room.parts.clients.lists().clone();
    let offered = catalog::offered(&lists, &room.parts.clients.missing);
    let effort = chosen.first().cloned().unwrap_or_default();
    let same = |e: &Engine, client, model: &str| e.client == client && e.model == model;
    let mut all = vec![];
    let mut family = None;
    let mut compare = vec![];
    for (client, model) in offered {
        if family != Some(client) { family = Some(client); all.push(Entry::header(catalog::title(client))); compare.push(Entry::header(catalog::title(client))); }
        let engine = catalog::choose(client, &model, &effort);
        let on = chosen.iter().any(|e| same(e, client, &model.id));
        let one = engine.clone();
        all.push(change(&me, catalog::short(&model.id, client, &lists), move |s| s.engines = vec![one.clone()]).on(on).note(catalog::detail(client, &model.id)));
        compare.push(change(&me, catalog::short(&model.id, client, &lists), move |s| {
            if let Some(i) = s.engines.iter().position(|e| e.client == engine.client && e.model == engine.model) { if s.engines.len() > 1 { s.engines.remove(i); } } else { s.engines.push(engine.clone()); }
        }).on(on));
    }
    all.push(Entry::line());
    all.push(Entry::more(t!("Comparar varios"), compare).icon("scales"));
    let levels: Vec<String> = chosen.first().map(|e| catalog::levels(e, &lists)).unwrap_or_default();
    if !levels.is_empty() {
        let now = chosen[0].effort.clone();
        let rows = levels.into_iter().map(|level| {
            let (on, lists, said) = (level == now, lists.clone(), catalog::label(&level).to_owned());
            change(&me, said, move |s| for e in &mut s.engines { if catalog::levels(e, &lists).contains(&level) { e.effort = level.clone(); } }).on(on)
        }).collect();
        all.push(Entry::more(tf!("Esfuerzo: {level}", level = catalog::label(&chosen[0].effort)), rows).icon("gauge"));
    }
    all
}

#[cfg(feature = "puppet")]
pub fn named(room: &mut Room, which: &str, cx: &mut Context<Room>) -> Vec<Entry> {
    let picked = room.parts.canvas.studio.as_ref().and_then(|s| s.pick.as_ref().map(|p| p.piece.clone())).unwrap_or_default();
    match which {
        "boards" => boards(room, cx), "places" => places(room, cx), "add" => offers(room, None, None, cx), "actions" => actions(room, &picked, cx),
        "versions" => versions(room, &picked, cx), "leads" => leads(room, &picked, cx), "history" => history(room, cx), "models" => models(room, cx), "writers" => writers(room, cx), "painters" => makers(room, Kind::Image, cx), "filmers" => makers(room, Kind::Video, cx), "feeders" => feeders(room, &picked, cx), "group" => group(room, None, cx),
        "part" => { let from = room.parts.canvas.studio.as_ref().and_then(|s| s.board.sources(&picked).first().map(|p| p.id.clone())).unwrap_or_default(); part(room, &picked, &from, cx) }
        _ => vec![],
    }
}
