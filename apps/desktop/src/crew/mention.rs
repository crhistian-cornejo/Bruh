//! «@» in the composer (`SuggestionList`, `Brain+Mentions.swift`): the agents as they are typed, and the message that names one
//! goes to it.
use super::{avatar, face};
use crate::{feel::{Moving, glide}, look::*, room::Room, typing::menu};
use bruh_core::{connectors::Connector, crew, model::Client};
use bruh_figure::Mood;
use bruh_system::chime::Chime;
use gpui::{prelude::*, *};
use gpui_component::input::{InlineToken, InlineTokenContext, InputContent, TextDecoration};

#[derive(Default)]
pub struct State { pub ids: Vec<String>, pub at: usize, spot: Moving, scroll: ScrollHandle, open: Option<String>, dismissed: Option<String>, /** The agents named in the field, with their faces. */ named: Vec<avatar::Named> }

/// The word being typed at the end, if it starts with «@».
pub fn token(text: &str) -> Option<&str> {
    let word = text.rsplit(char::is_whitespace).next()?;
    word.strip_prefix('@').filter(|rest| !rest.contains(['@', '/', '#']))
}
/// The best matches first; names that only resemble what was typed appear when nothing else does (`CatalogEntry.search`).
pub fn search(typed: &str, names: &[String]) -> Vec<usize> {
    let wanted = crew::key(typed);
    if wanted.is_empty() { return (0..names.len()).collect(); }
    let mut found: Vec<(u8, usize)> = names.iter().enumerate().filter_map(|(i, name)| {
        let name = crew::key(name);
        if name == wanted { return Some((0, i)); }
        if name.starts_with(&wanted) { return Some((1, i)); }
        name.find(&wanted).map(|at| (if name[..at].chars().last().is_some_and(char::is_alphanumeric) { 3 } else { 2 }, i))
    }).collect();
    if found.is_empty() && wanted.chars().count() > 3 { found = names.iter().enumerate().filter(|(_, name)| near(&wanted, &crew::key(name))).map(|(i, _)| (0, i)).collect(); }
    found.sort();
    found.into_iter().map(|f| f.1).collect()
}
/// One wrong, missing, extra or swapped letter at the start of the name.
fn near(text: &str, name: &str) -> bool {
    let a: Vec<char> = text.chars().collect();
    let b: Vec<char> = name.chars().take(a.len() + 1).collect();
    let Some(i) = (0..a.len()).find(|&i| i >= b.len() || a[i] != b[i]) else { return true };
    let rest = |x: usize, y: usize| b[y.min(b.len())..].starts_with(&a[x.min(a.len())..]);
    rest(i + 1, i + 1) || rest(i + 1, i) || rest(i, i + 1) || (i + 1 < a.len() && i + 1 < b.len() && a[i] == b[i + 1] && a[i + 1] == b[i] && rest(i + 2, i + 2))
}
/// The draft with the word being typed changed for the name of that agent.
pub fn chosen(text: &str, name: &str) -> String {
    let word = text.rsplit(char::is_whitespace).next().filter(|w| w.starts_with('@')).map_or(0, str::len);
    let mut head = text[..text.len() - word].to_owned();
    if head.chars().last().is_some_and(|c| !c.is_whitespace()) { head.push(' '); }
    format!("{head}@{name} ")
}

/// The connector mentioned with its whole name, as a word: not part of an address nor of a path.
pub(crate) fn named(words: &str, all: &[Connector]) -> Option<Connector> {
    let text = words.to_lowercase();
    all.iter().filter(|c| {
        let tag = format!("@{}", c.name.to_lowercase());
        c.name.chars().count() > 1 && text.match_indices(&tag).any(|(at, _)| text[..at].chars().next_back().is_none_or(char::is_whitespace) && text[at + tag.len()..].chars().next().is_none_or(|n| n.is_whitespace() || ",.;:!?)".contains(n)))
    }).max_by_key(|c| c.name.len()).cloned()
}
/// Where each whole «@name» of the text is, the longest name first: what the field highlights (`Brain.marks`).
pub fn marks(text: &str, names: &[String]) -> Vec<(std::ops::Range<usize>, usize)> {
    let mut order: Vec<usize> = (0..names.len()).filter(|&i| names[i].chars().count() > 1).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(names[i].len()));
    text.match_indices('@').filter(|(at, _)| text[..*at].chars().next_back().is_none_or(char::is_whitespace)).filter_map(|(at, _)| order.iter().find_map(|&i| {
        let mut rest = text[at + 1..].char_indices();
        for wanted in names[i].chars() { if !rest.next()?.1.to_lowercase().eq(wanted.to_lowercase()) { return None; } }
        let (end, next) = rest.next().map_or((text.len(), None), |(n, c)| (at + 1 + n, Some(c)));
        next.is_none_or(|c| c.is_whitespace() || ",.;:!?)".contains(c)).then_some((at..end, i))
    })).collect()
}
/// Where each «/name» of a skill that will be used is.
fn skills(text: &str, all: &[bruh_core::skills::Skill]) -> Vec<std::ops::Range<usize>> {
    text.split_whitespace().filter_map(|word| {
        bruh_core::skills::written(word, all)?;
        let at = word.as_ptr() as usize - text.as_ptr() as usize;
        Some(at..at + word.trim_end_matches([',', '.', ';', ':', '!', '?', ')']).len())
    }).collect()
}
/// Every app of this computer that can be named, with where it is. Asked only when the text has an «@».
fn local_apps(room: &Room) -> (Vec<String>, Vec<std::path::PathBuf>) { room.body.hands.installed().into_iter().map(|a| (a.name, a.path)).unzip() }
/// The names in the field: an agent as its pill, the rest in the accent colour. Called every time the composer is drawn.
pub fn mark(room: &mut Room, cx: &mut Context<Room>) {
    let text = room.fields.text.read(cx).value().to_string();
    let mut named = agents(&text, cx);
    let mut found: Vec<std::ops::Range<usize>> = if text.contains('@') {
        let mut names: Vec<String> = vec![];
        names.extend(room.desk.connections.connectors().into_iter().map(|c| c.name));
        names.extend(local_apps(room).0);
        // An agent goes before an app of the same name, as when it is sent.
        marks(&text, &names).into_iter().map(|m| m.0).filter(|r| !named.iter().any(|n| n.range.start == r.start)).collect()
    } else { vec![] };
    if text.contains('/') { found.extend(skills(&text, &room.desk.skills())); }
    found.sort_by_key(|r| r.start);
    let dark = avatar::dark(cx);
    let accent: Hsla = rgb(if dark { 0x0a84ff } else { 0x007aff }).into();
    let style = HighlightStyle { color: Some(accent), ..HighlightStyle::default() };
    let mut decorations: Vec<TextDecoration> = found.into_iter().map(|range| TextDecoration::new(range, style)).collect();
    let pulls = crate::pulls::field::marks(room, &text, cx);
    decorations.retain(|d| !pulls.iter().any(|p| p.range.start < d.range.end && d.range.start < p.range.end));
    decorations.extend(pulls);
    // The name of a conversation may be the one of an app too: once it is of that, it is only of that.
    let linked = crate::typing::linked::marks(room, &text, cx);
    decorations.retain(|d| !linked.iter().any(|p| p.range.start < d.range.end && d.range.start < p.range.end));
    named.retain(|n| !linked.iter().any(|p| p.range.start < n.range.end && n.range.start < p.range.end));
    decorations.extend(linked);
    decorations.sort_by_key(|d| d.range.start);
    if let Some(rage) = room.parts.typing.rage.decoration(&text, dark, cx.reduce_motion()) {
        decorations.retain(|d| d.range.end <= rage.range.start || d.range.start >= rage.range.end);
        decorations.push(rage);
        decorations.sort_by_key(|d| d.range.start);
    }
    room.fields.text.update(cx, |f, cx| {
        f.set_decorations(decorations, cx);
        let chosen = f.selected_range();
        // One that is being corrected by hand has the caret inside, and is words until it leaves.
        let whole = |n: &&avatar::Named| ![chosen.start, chosen.end].iter().any(|at| n.range.start < *at && *at < n.range.end);
        let pieces = pieced(&f.content(), named.iter().filter(whole).map(|n| (n.range.clone(), n.id())));
        // It only refuses while an accent is being composed: the names stay as words until it is.
        let _ = f.set_tokens(pieces, cx);
    });
    room.parts.crew.mention.named = named;
}
/// The words with those agents as pieces, and the pieces of other kinds they already had.
pub fn pieced(old: &InputContent, agents: impl Iterator<Item = (std::ops::Range<usize>, String)>) -> InputContent {
    let words = old.text().clone();
    let new = agents.map(|(range, id)| { let said = words[range.clone()].to_owned(); let name = said.trim_start_matches('@').to_owned(); (range, InlineToken::new(id, said).with_label(name)) });
    let others = old.tokens().iter().filter(|t| !t.token().id().starts_with("agent ")).map(|t| (t.range(), t.token().clone()));
    new.chain(others).fold(InputContent::new(words.clone()), |all, (range, one)| all.clone().with_token(range, one).unwrap_or(all))
}
/// Whether the field names an agent: its rows open for the pills.
pub fn any(room: &Room) -> bool { !room.parts.crew.mention.named.is_empty() }
/// How the field paints its pieces: the agents with their faces, and the terms of the dictation.
pub fn piece(room: &Room) -> impl Fn(&InlineTokenContext, &mut Window, &mut App) -> AnyElement + 'static {
    let named = room.parts.crew.mention.named.clone();
    move |one, window, cx| match named.iter().find(|n| n.id() == one.token().id().as_ref()) {
        Some(n) => n.chip(one.token().label().clone(), one.is_selected(), one.line_height(), one.available_width(), cx),
        None => crate::typing::voice::token(one, window, cx),
    }
}
/// Every agent by its name, with its face for the words. It is apart from the room because an answer that is done draws itself.
#[derive(Default)]
struct Called(Vec<(String, avatar::Named)>);
impl Global for Called {}
/// Looks at who there is, and at the faces already drawn. Called every time the window is drawn.
pub fn gather(room: &mut Room, window: &Window, cx: &mut Context<Room>) {
    let who: Vec<(String, usize)> = room.desk.read(|s| s.crew.members.iter().map(|m| (m.profile.name.clone(), avatar::guise(&m.profile))).collect());
    let now: Vec<_> = who.into_iter().map(|(name, tone)| { let face = avatar::Named::new(room, 0..0, tone, window); (name, face) }).collect();
    let same = cx.try_global::<Called>().is_some_and(|c| c.0.len() == now.len() && c.0.iter().zip(&now).all(|(a, b)| a.0 == b.0 && a.1.same(&b.1)));
    if !same { cx.set_global(Called(now)); }
}
/// The agents named in some words, each with its face.
pub fn agents(text: &str, cx: &App) -> Vec<avatar::Named> {
    let Some(all) = cx.try_global::<Called>().filter(|_| text.contains('@')) else { return vec![] };
    let names: Vec<String> = all.0.iter().map(|a| a.0.clone()).collect();
    marks(text, &names).into_iter().map(|(range, i)| { let mut one = all.0[i].1.clone(); one.range = range; one }).collect()
}
/// The pills of the pull requests and the links over the field. It is painted after the words, where they are in this frame.
pub fn overlay(room: &Room) -> Option<AnyElement> {
    let mut pulls = crate::pulls::field::spots(room);
    pulls.extend(crate::typing::linked::spots(room));
    if pulls.is_empty() { return None; }
    let field = room.fields.text.clone();
    Some(canvas(|_, _, _| (), move |_, _, window, cx| {
        let field = field.clone();
        let (seen, row) = (field.read(cx).input_bounds(), window.line_height());
        // Only what is in sight of the field: a long message scrolls inside of it.
        window.with_content_mask(Some(ContentMask { bounds: seen.dilate(px(4.0)) }), |window| {
            for one in &pulls { let field = field.clone(); let places: Vec<_> = one.places().map(|r| (r.clone(), field.read(cx).range_to_bounds(&r))).collect(); one.paint(|r| places.iter().find(|p| p.0 == *r).and_then(|p| p.1), row, window, cx); }
        });
    }).absolute().inset_0().into_any_element())
}
/// The app of this computer that the message names, unless it is a connector or one of yours.
fn mentioned_app(room: &Room, words: &str) -> Option<std::path::PathBuf> {
    if !words.contains('@') { return None; }
    let (names, mut paths) = local_apps(room);
    let taken: Vec<String> = room.desk.connections.connectors().into_iter().map(|c| c.name.to_lowercase()).collect();
    let at = marks(words, &names).into_iter().map(|m| m.1).find(|&i| !taken.contains(&names[i].to_lowercase()))?;
    Some(paths.swap_remove(at))
}
/// What a row of the list is: one of yours, a document of the conversation, a tool of Bruh, a connector or an app of this computer.
const APP: &str = "app:";
const LOCAL: &str = "local:";
const DOC: &str = "doc:";
const TOOL: &str = "tool:";
const THREAD: &str = "thread:";

/// What Bruh does with a message besides sending it: its key, its name and its icon. Two models are only compared from the start.
fn tools(room: &Room) -> Vec<(&'static str, &'static str, &'static str)> {
    let mut all = vec![("goal", t!("Objetivo"), "target"), ("dig", t!("Investigar a fondo"), "binoculars")];
    if room.chat.is_none() { all.push(("compare", t!("Comparar modelos"), "scales")); }
    all.push(("science", "Bruh Ciencia", "flask"));
    all
}
fn use_tool(room: &mut Room, key: &str, window: &mut Window, cx: &mut Context<Room>) {
    match key {
        "goal" => (room.goal, room.comparing, room.dig) = (true, false, false),
        "dig" => if !room.dig { crate::typing::dig::toggle(room, window, cx) },
        "compare" => if !room.comparing { crate::typing::additions::compare(room) },
        _ => crate::science::open(room, window, cx),
    }
}

/// The panel over the field, while an «@» word is being typed.
pub fn suggestions(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<Div> {
    let text = room.fields.text.read(cx).value().to_string();
    // After «el hilo» only the conversations are offered.
    let said = if token(&text).is_none() { crate::typing::linked::typed(room, &text) } else { None };
    let Some(typed) = token(&text).or(said.as_deref()).filter(|_| room.parts.crew.mention.dismissed.as_deref() != Some(text.as_str())) else {
        room.parts.crew.mention.open = None;
        room.parts.crew.mention.ids.clear();
        return None;
    };
    let (typed, only) = (typed.to_owned(), said.is_some());
    let mut all: Vec<(String, String, String, usize, Client)> = room.desk.read(|s| s.crew.members.iter().map(|m| { let p = &m.profile; (p.id.clone(), p.name.clone(), p.model.clone(), avatar::guise(p), p.client) }).collect());
    // In a group, those in it before the rest.
    if let Some(band) = room.current().and_then(|c| c.band) { all.sort_by_key(|a| band.members.iter().position(|m| *m == a.0).unwrap_or(usize::MAX)); }
    // The agents, then the documents of the conversation, the tools, the connectors and then the apps of this computer (`Brain.entries`).
    let apps = if only { Default::default() } else { room.desk.connections.connectors() };
    let mut local: Vec<String> = room.body.hands.installed().into_iter().map(|a| a.name).filter(|n| !apps.iter().any(|c| c.name.eq_ignore_ascii_case(n))).collect();
    let docs = if only { Default::default() } else { crate::typing::hand::documents(room) };
    let mut tools = tools(room);
    if only { all.clear(); local.clear(); tools.clear(); }
    let threads = crate::typing::linked::offered(room, &typed);
    // Where the conversations begin, the tools, the connectors and the apps.
    let talks = all.len() + docs.len();
    let one = talks + threads.len();
    let (mid, two) = (one + tools.len(), one + tools.len() + apps.len());
    let names: Vec<String> = all.iter().map(|a| a.1.clone()).chain(docs.iter().map(|d| d.name.clone())).chain(threads.iter().map(|t| t.name.clone())).chain(tools.iter().map(|t| t.1.to_owned())).chain(apps.iter().map(|c| c.name.clone())).chain(local.iter().cloned()).collect();
    let mut found = search(&typed, &names);
    found.truncate(60);
    let id_of = |i: usize| if i < all.len() { all[i].0.clone() } else if i < talks { format!("{DOC}{}", docs[i - all.len()].path.display()) } else if i < one { format!("{THREAD}{}", threads[i - talks].id) } else if i < mid { format!("{TOOL}{}", tools[i - one].0) } else if i < two { format!("{APP}{}", apps[i - mid].id) } else { format!("{LOCAL}{}", names[i]) };
    let s = &mut room.parts.crew.mention;
    s.ids = found.iter().map(|&i| id_of(i)).collect();
    if s.open.as_deref() != Some(typed.as_str()) { s.open = Some(typed.clone()); s.at = 0; s.scroll.scroll_to_item(0); }
    s.at = s.at.min(s.ids.len().saturating_sub(1));
    let l = Look::of(cx);
    let at = s.at;
    let place = at as f32 * 34.0;
    if cx.reduce_motion() { s.spot.jump(place) } else { s.spot.to(place, glide()) }
    if s.spot.moving() { window.request_animation_frame(); }
    let (spot, scroll) = (s.spot.value(), s.scroll.clone());
    let accent: Hsla = rgb(if avatar::dark(cx) { 0x0a84ff } else { 0x007aff }).into();
    let rows: Vec<AnyElement> = found.iter().enumerate().map(|(n, &i)| {
        let (id, name) = (id_of(i), names[i].clone());
        let (picture, detail) = match all.get(i) {
            Some((_, _, model, tone, client)) => (face(room, *tone, Mood::Warm, 24.0, Some(*client), window, cx).into_any_element(), tf!("Agente · {}", super::model_name(*client, model))),
            None if i < talks => { let path = &docs[i - all.len()].path; (div().size(px(24.0)).flex_none().flex().items_center().justify_center().child(crate::cards::files::mark(path, 20.0, cx)).into_any_element(), crate::cards::files::facts(path)) }
            None if i < one => (div().size(px(24.0)).flex_none().flex().items_center().justify_center().child(glyph("message-circle", 18.0, l.ink)).into_any_element(), threads[i - talks].detail.clone()),
            None if i < mid => (div().size(px(24.0)).flex_none().flex().items_center().justify_center().child(glyph(tools[i - one].2, 18.0, l.ink)).into_any_element(), t!("Función").into()),
            None => (crate::links::logo(&name, 24.0, &l).into_any_element(), if id.starts_with(APP) { t!("Conector").into() } else { t!("Aplicación").into() }),
        };
        div().id(SharedString::from(format!("mention-{id}"))).relative().h(px(32.0)).px(px(8.0)).flex().flex_none().items_center().gap(px(8.0)).cursor_pointer()
            .child(picture).child(div().min_w_0().truncate().text_size(px(13.0)).line_height(px(16.0)).child(name)).child(div().flex_1())
            .child(div().flex_none().text_size(px(10.0)).line_height(px(13.0)).text_color(l.soft).child(detail))
            .on_mouse_move(cx.listener(move |room, _, _, cx| if room.parts.crew.mention.at != n { room.parts.crew.mention.at = n; cx.notify(); }))
            .on_click(cx.listener(move |room, _, window, cx| { room.parts.crew.mention.at = n; take(room, window, cx) })).into_any_element()
    }).collect();
    let empty = rows.is_empty();
    let tall = (rows.len() as f32 * 34.0).min(186.0);
    // What was typed is the name of the one that could be made.
    let new = crew::handle(&typed);
    let new = if empty { new } else { String::new() };
    let words = if new.is_empty() { t!("Nuevo agente…").to_owned() } else { tf!("Crear el agente «{new}»…", new = new) };
    let make = crate::feel::stir("mention-new", div().id("mention-new").h(px(30.0)).px(px(8.0)).flex().flex_none().items_center().gap(px(8.0)).rounded(px(9.0)).cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.06)))
        .child(div().w(px(24.0)).flex_none().flex().justify_center().child(glyph("plus", 16.0, l.ink))).child(div().min_w_0().truncate().text_size(px(13.0)).child(words))
        .on_click(cx.listener(move |room, _, window, cx| {
            // The «@» that brought here would be left alone in the message.
            let text = room.fields.text.read(cx).value().to_string();
            if token(&text) == Some("") { let rest = text[..text.len() - 1].to_owned(); room.fields.text.update(cx, |f, cx| f.set_value(rest, window, cx)); }
            room.parts.crew.mention.ids.clear();
            room.create_agent(window, cx);
            let profile = crew::Profile { name: new.clone(), ..Default::default() };
            super::edit(room, profile, window, cx);
        })));
    let list = div().relative().h(px(tall)).child(div().id("mentions").size_full().overflow_y_scroll().track_scroll(&scroll).flex().flex_col().gap(px(2.0))
        .children(rows))
        .child(div().absolute().left_0().right_0().top(px(spot + f32::from(scroll.offset().y))).h(px(32.0)).rounded(px(9.0)).bg(accent.opacity(0.19)).when(spot + f32::from(scroll.offset().y) > tall - 20.0 || spot + f32::from(scroll.offset().y) < -12.0, |d| d.invisible()));
    Some(sheet(&l)
        .child(div().px(px(6.0)).flex().items_center().justify_between()
            .child(div().text_size(px(13.0)).line_height(px(16.0)).font_weight(FontWeight::BOLD).child(if only { t!("Hilos") } else if docs.is_empty() && !threads.is_empty() { t!("Agentes, hilos y aplicaciones") } else if docs.is_empty() { t!("Agentes y aplicaciones") } else { t!("Agentes, documentos y aplicaciones") }))
            .child(div().text_size(px(10.0)).line_height(px(13.0)).text_color(l.soft).child(t!("↑ ↓  Elegir    ⇥  Añadir"))))
        .child(if empty { div().py(px(8.0)).flex().justify_center().text_size(px(13.0)).text_color(l.soft).child(t!("Sin coincidencias")).into_any_element() } else { list.into_any_element() })
        .when(!only, |d| d.child(div().h(px(1.0)).flex_none().bg(l.ink.opacity(0.1))).child(make)))
}

fn take(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let s = &room.parts.crew.mention;
    let Some(id) = s.ids.get(s.at).cloned() else { return };
    if let Some(path) = id.strip_prefix(DOC) {
        // Its sheet over the field says it: what was typed to find it goes.
        room.body.chimes.play(Chime::Pick);
        let text = room.fields.text.read(cx).value().to_string();
        let rest = crate::typing::suggest::without(&text).to_owned();
        room.parts.crew.mention.ids.clear();
        room.fields.write(rest, window, cx);
        crate::typing::hand::put(room, std::path::Path::new(path), window, cx);
        return crate::typing::touch::align();
    }
    if let Some(thread) = id.strip_prefix(THREAD) {
        room.parts.crew.mention.ids.clear();
        let text = room.fields.text.read(cx).value().to_string();
        if let Some(text) = crate::typing::linked::chosen(room, &text, thread) { room.body.chimes.play(Chime::Pick); room.fields.write(text, window, cx); }
        crate::typing::touch::align();
        return cx.notify();
    }
    if let Some(key) = id.strip_prefix(TOOL) {
        room.body.chimes.play(Chime::Pick);
        // What was typed to find it goes: its chip over the field says it.
        let rest = crate::typing::suggest::without(&room.fields.text.read(cx).value()).to_owned();
        room.parts.crew.mention.ids.clear();
        room.fields.write(rest, window, cx);
        use_tool(room, key, window, cx);
        crate::typing::touch::align();
        return cx.notify();
    }
    let name = if let Some(app) = id.strip_prefix(APP) {
        // A connector goes with the message, as when it is chosen from its page.
        let Some(chosen) = room.desk.connections.connectors().into_iter().find(|c| c.id == app) else { return };
        let name = chosen.name.clone();
        crate::links::choose(room, chosen, window, cx);
        name
    } else if let Some(local) = id.strip_prefix(LOCAL) { local.to_owned() } else {
        let Some(name) = room.desk.read(|s| s.crew.member(&id).map(|m| m.profile.name.clone())) else { return };
        name
    };
    room.body.chimes.play(Chime::Pick);
    let text = chosen(&room.fields.text.read(cx).value(), &name);
    room.parts.crew.mention.ids.clear();
    room.fields.write(text, window, cx);
    crate::typing::touch::align();
    cx.notify();
}
/// The arrows, Tab, Return and Escape, while the panel is there.
pub fn key(room: &mut Room, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let m = &stroke.modifiers;
    let text = room.fields.text.read(cx).value().to_string();
    if room.parts.crew.mention.open.is_none() || token(&text).is_none() && crate::typing::linked::typed(room, &text).is_none() || menu::is_open(cx) || crate::typing::picker::is_open(room) || m.platform || m.control || m.alt || m.shift || !room.fields.text.focus_handle(cx).is_focused(window) { return false; }
    let s = &mut room.parts.crew.mention;
    // Offered without «@», Return still sends: the words may be an ordinary sentence. Tab or the arrows choose.
    if stroke.key == "enter" && s.at == 0 && token(&text).is_none() { return false; }
    let count = s.ids.len();
    match stroke.key.as_str() {
        "up" if count > 0 => { s.at = (s.at + count - 1) % count; s.scroll.scroll_to_item(s.at); }
        "down" if count > 0 => { s.at = (s.at + 1) % count; s.scroll.scroll_to_item(s.at); }
        "tab" | "enter" if count > 0 => take(room, window, cx),
        "escape" => { s.dismissed = Some(text); s.open = None; s.ids.clear(); }
        _ => return false,
    }
    cx.notify();
    true
}

/// A message that names agents goes to them, and «crea un agente…» fills in the form. True when the message was taken.
pub fn send(room: &mut Room, words: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let team: Vec<String> = room.desk.read(|s| s.addressed(room.chat.as_deref(), words));
    if !team.is_empty() {
        let id = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } };
        room.notice = None;
        crate::pulls::field::sent(room, &id, words);
        let files = std::mem::take(&mut room.files);
        let workspace = room.of(|c| c.copy.as_ref().map(|k| k.root.clone()).or_else(|| c.project.clone())).unwrap_or(room.new.project.clone());
        room.desk.assign(&id, words, &team, files, workspace.map(Into::into));
    } else {
        // A whole name typed or pasted by hand chooses its connector too (`resolveTags`).
        if room.parts.links.chosen.is_none() { room.parts.links.chosen = named(words, &room.desk.connections.connectors()); }
        // An app of this computer named in it goes along for the model to know which one.
        if let Some(path) = mentioned_app(room, words) {
            let id = match &room.chat { Some(id) => id.clone(), None => { let id = room.desk.start(room.new.clone()); room.chat = Some(id.clone()); id } };
            room.desk.name_app(&id, words.trim(), &path);
        }
        if !room.files.is_empty() { return false; }
        let offered: Vec<(Client, String)> = super::by_name(super::offered(room));
        let projects: Vec<String> = room.desk.read(|s| s.prefs.projects.clone());
        let Some(profile) = crew::draft(words, &offered, &projects) else { return false };
        super::edit(room, profile, window, cx);
        crate::stage::open(room, crate::stage::Page::Agents, window, cx);
    }
    room.fields.text.update(cx, |f, cx| f.set_value("", window, cx));
    room.list.scroll_to_end();
    cx.notify();
    true
}

#[cfg(test)]
mod tests {
    use super::{Connector, marks, named, skills};
    #[test]
    fn the_skills_are_marked() {
        let one = |name: &str| bruh_core::skills::Skill { name: name.into(), path: String::new(), enabled: true, ..Default::default() };
        let all = [one("mio:revisar"), one("dibujar")];
        assert_eq!(skills("añade y /revisar, por favor", &all), [9..17]);
        assert_eq!(skills("usa /revisar y /dibujar", &all), [4..12, 15..23]);
        assert!(skills("src/revisar", &all).is_empty() && skills("/nada", &all).is_empty());
    }
    #[test]
    fn whole_names_are_marked() {
        let names: Vec<String> = ["Google", "Google Drive", "Gmail"].map(String::from).to_vec();
        let found = |text: &str| marks(text, &names).into_iter().map(|(r, i)| (text[r].to_owned(), i)).collect::<Vec<_>>();
        assert_eq!(found("@google drive y @Gmail, ya"), [("@google drive".to_owned(), 1), ("@Gmail".to_owned(), 2)]);
        assert!(found("ana@gmail.com @Gmailes").is_empty());
    }
    #[test]
    fn a_connector_by_its_whole_name() {
        let all = [Connector::new("a", "Gmail"), Connector::new("b", "Google Drive")];
        let id = |text: &str| named(text, &all).map(|c| c.id);
        assert_eq!([id("busca en @google drive, porfa"), id("@Gmail qué hay")], [Some("b".into()), Some("a".into())]);
        assert_eq!([id("ana@gmail.com"), id("@Gmailes")], [None, None]);
    }
}
