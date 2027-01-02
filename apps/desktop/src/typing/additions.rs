//! What the two round buttons at the left of the field open: what can be made or attached, and
//! what Bruh is allowed to do (`AccessButton.swift`).
use crate::speech::tip::Named as _;
use super::{controls, menu::{self, Entry}};
use crate::look::{Look, glyph};
use crate::room::Room;
use bruh_core::model::{Access, Client, Engine};
use gpui::{prelude::*, *};

fn does(room: &WeakEntity<Room>, one: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> impl Fn(&mut Window, &mut App) + 'static {
    let room = room.clone();
    move |window, cx| { let _ = room.update(cx, |room, cx| { one(room, window, cx); cx.notify(); }); }
}
/// Another project for what comes next: once a conversation has begun, that is a new one, as `Brain.enter` does.
pub fn set_project(room: &mut Room, path: Option<String>, window: &mut Window, cx: &mut Context<Room>) {
    room.desk.prefer(|p| p.project = path.clone());
    match room.front() {
        Some(c) if !c.items.is_empty() && c.band.is_none() => room.show(None, window, cx),
        // One that is open and still empty takes it too, and a group, which is one place whatever it works on.
        Some(c) => { let (id, path) = (c.id.clone(), path.clone()); room.desk.edit(&id, |c| c.project = path.clone()); }
        None => {}
    }
    room.new.project = path;
    super::touch::align();
}
/// Comparing starts with one of each family.
pub fn compare(room: &mut Room) {
    room.comparing = !room.comparing;
    (room.goal, room.dig, room.parts.swarm.active) = (false, false, false);
    if room.compare.len() < 2 { room.compare = vec![Engine::new(Client::Claude, "claude-opus-5-6", "high"), Engine::new(Client::Codex, "gpt-6.3-astra", "high")]; }
}

/// What is attached, and the groups of what can be named: each one writes its «@» and opens its list (`crew::mention`).
fn entries(room: &Entity<Room>, cx: &App) -> Vec<Entry> {
    use crate::crew::mention::{Kind, begin};
    let weak = room.downgrade();
    let mut all = vec![
        Entry::row(t!("Adjuntar archivos…"), does(&weak, |room, window, cx| room.choose_files(window, cx))).icon("paperclip"),
        Entry::row(t!("La ventana de delante"), does(&weak, crate::life::attach_window)).icon("app-window"),
        Entry::line(),
    ];
    let pictured = !super::images::of(&room.read(cx).files).is_empty();
    all.extend(Kind::ALL.into_iter().filter(|k| *k != Kind::Images || pictured).map(|kind| Entry::row(kind.title(), does(&weak, move |room, window, cx| begin(room, kind, window, cx))).icon(kind.icon())));
    all.push(Entry::line());
    if crate::canvas::wanted(room.read(cx)).is_some() { all.push(Entry::row(t!("Salir del lienzo"), does(&weak, crate::canvas::toggle)).icon("shapes")); }
    // The field of a group has nothing around it: its project is chosen here.
    if crate::crew::bands::speaking(room.read(cx)) {
        let now = room.read(cx).front().and_then(|c| c.project.clone());
        all.push(Entry::more(t!("Proyecto"), super::pill::projects(room, now.as_deref(), cx)).icon("folder"));
    } else { all.push(super::create::menu(&weak)); }
    all
}

/// The round «+».
pub fn add(cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    let room = cx.entity().downgrade();
    let face = controls::hover("add-face", 28.0, transparent_black(), move |p| {
        controls::sym("plus", 18.0 * p.scale, l.ink)
    }, cx);
    let open = menu::is_open(cx);
    menu::trigger("add", false, move |_, cx| room.upgrade().map(|room| entries(&room, cx)).unwrap_or_default(), face)
        .when(!open, |d| d.says(t!("Adjuntar"), "")).aria_label(t!("Añadir"))
}

/// Canonical icon name for each access mode (`Trust.Access`).
pub fn symbol_of(access: Access) -> &'static str {
    match access {
        Access::Ask => "hand",
        Access::Auto => "circle-check",
        Access::Full => "shield-alert",
        Access::Plan => "clipboard-list",
        Access::Read => "glasses",
    }
}
/// The mode currently shown on the composer's access button.
fn shown_access(now: Access, level: Access) -> Access {
    if now == Access::Plan { Access::Plan } else if now.looks() { level } else { now }
}
/// Extra width over a 28px round button when the access button displays its name beside its icon.
pub fn access_extra(now: Access, level: Access, tight: bool, window: &Window, cx: &App) -> f32 {
    if tight { return 0.0; }
    let name = shown_access(now, level).name();
    let run = TextRun { len: name.len(), font: Font { weight: FontWeight::MEDIUM, ..font(gpui_component::Theme::global(cx).font_family.clone()) }, color: black(), background_color: None, underline: None, strikethrough: None };
    let text = f32::from(window.text_system().shape_line(name.to_owned().into(), px(12.0), &[run], None).width).ceil();
    // 9px horizontal padding on each side + 16px icon + 5px gap.
    (18.0 + 16.0 + 5.0 + text - 28.0).max(0.0)
}
/// How much it may do, always in sight beside the «+» (`AccessButton`).
pub fn access(now: Access, level: Access, tight: bool, cx: &mut Context<Room>) -> Stateful<Div> {
    let l = Look::of(cx);
    let room = cx.entity().downgrade();
    let planning = now == Access::Plan;
    // While it only plans, the level of before is still the one chosen.
    let level = if now.looks() { level } else { now };
    let shown = shown_access(now, level);
    let symbol = symbol_of(shown);
    let name = shown.name();
    let full = shown == Access::Full;
    let ink = if full { l.bad } else { l.ink };
    // Only full access keeps its tinted ground: it is a warning, and the others are not.
    let ground = if full { l.bad.opacity(if l.paper.l < 0.5 { 0.18 } else { 0.12 }) } else { transparent_black() };
    let face = if tight {
        crate::feel::tap("access-face", move |p, _, _| {
            div().relative().w(px(28.0 * p.scale)).h(px(28.0 * p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(ground)
                .child(glyph(symbol, 18.0 * p.scale, ink)).child(controls::glow(p, ink))
        }).w(px(28.0)).h(px(28.0))
    } else {
        crate::feel::tap("access-face", move |p, _, _| {
            div().relative().h(px(28.0 * p.scale)).px(px(9.0)).flex().items_center().gap(px(5.0)).rounded(crate::look::corner::BUTTON).bg(ground)
                .text_size(px(12.0 * p.scale)).font_weight(FontWeight::MEDIUM).text_color(ink)
                .child(glyph(symbol, 16.0 * p.scale, ink))
                .child(div().whitespace_nowrap().child(name))
                .child(controls::glow(p, ink))
        }).h(px(28.0))
    };
    let open = menu::is_open(cx);
    let tip = if tight { name } else { shown.brief() };
    menu::trigger("access", false, move |_, _| {
        let mut all = vec![Entry::header(t!("Qué puede hacer Bruh"))];
        all.extend(levels(&room, level, planning));
        all
    }, face).when(!open, |d| d.says(tip, "")).aria_label(SharedString::from(tf!("Acceso: {name}", name = name)))
}
/// The levels there are, with the one of now marked: the menu of its button and the one of the title.
pub fn levels(room: &WeakEntity<Room>, level: Access, planning: bool) -> Vec<Entry> {
    let row = |one: Access, on: bool, run: Box<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>| {
        Entry::row(one.name(), does(room, run)).symbol(symbol_of(one)).note(one.brief()).on(on).danger(one == Access::Full)
    };
    let mut all: Vec<Entry> = vec![];
    all.extend(Access::LEVELS.map(|one| row(one, level == one, Box::new(move |room, _, cx| room.choose_access(one, cx)))));
    all.push(Entry::line());
    all.push(row(Access::Plan, planning, Box::new(move |room, _, cx| room.plan_first(!planning, level, cx))));
    all
}

/// How full the memory of the model is, as a ring beside its name (from Monocode): quiet until there is little left. A click
/// offers summing up. On the small card it only appears once it matters. `worded` says beside it how much there is.
pub fn memory(room: &Room, tight: bool, worded: bool, window: &mut Window, cx: &mut Context<Room>) -> Option<Stateful<Div>> {
    let chat = room.front()?;
    let (used, counted) = bruh_core::compact::held(&chat)?;
    // Who does not say how much it holds may have said it in another conversation.
    let size = chat.context.map(|c| c.window).filter(|w| *w > 0).unwrap_or_else(|| room.desk.room_of(&chat.engine));
    let part = if size == 0 { 0.0 } else { (used as f32 / size as f32).min(1.0) };
    if tight && part < 0.5 { return None; }
    let l = Look::of(cx);
    let compacting = room.desk.read(|s| s.live.get(&chat.id).is_some_and(|live| live.compacting));
    let limit = bruh_core::compact::limit(&chat, room.desk.read(|s| s.prefs.sums()));
    let ink = if compacting { crate::scenery::thread(cx) } else { level(part).unwrap_or(l.soft) };
    let grown = crate::feel::follow("memory-part", part, crate::feel::smooth(0.5), window, cx);
    let me = cx.entity().downgrade();
    let ready = !room.live() && bruh_core::compact::can_compact(&chat);
    let drawn = move |size: f32| canvas(|_, _, _| (), move |b, _, window, _| {
        ring(b, 1.0, ink.opacity(0.25), window);
        ring(b, grown, ink, window);
    }).size(px(size));
    let about = if counted { "" } else { "~" };
    let said: SharedString = format!("{about}{}", thousands(used)).into();
    let filled = (size > 0).then(|| SharedString::from(format!("{about}{:.0} %", part * 100.0)));
    let face: AnyElement = if worded {
        div().h(px(28.0)).px(px(8.0)).flex().items_center().gap(px(7.0)).rounded(crate::look::corner::BUTTON).cursor_pointer().hover(move |d| d.bg(l.ink.opacity(0.06))).text_size(px(12.0)).line_height(px(16.0)).whitespace_nowrap().font_features(FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)])))
            .when_some(filled, |d, filled| d.child(drawn(13.0)).child(div().mr(px(5.0)).font_weight(FontWeight::MEDIUM).text_color(ink).child(filled)))
            .child(div().flex().gap(px(4.0)).child(div().font_weight(FontWeight::MEDIUM).text_color(l.ink).child(said)).child(div().text_color(l.soft).child("tokens"))).into_any_element()
    } else { controls::hover("memory-face", 28.0, transparent_black(), move |p| drawn(14.0 * p.scale), cx).into_any_element() };
    let words = if compacting { t!("Compactando el contexto…").into() } else if !counted { t!("Contexto aproximado: este modelo no lo dice").into() } else { tf!("Contexto al {} %", format!("{:.0}", part * 100.0)) };
    let open = menu::is_open(cx);
    let header = if size == 0 {
        tf!("Unos {} tokens en la conversación", thousands(used))
    } else if compacting {
        tf!("{} de {} · compactando", thousands(used), thousands(size))
    } else if limit > 0 {
        tf!("{} de {} · compacta en {}", thousands(used), thousands(size), thousands(limit))
    } else {
        tf!("{} de {}", thousands(used), thousands(size))
    };
    Some(menu::trigger("memory", false, move |_, _| vec![
        Entry::header(header.clone()),
        Entry::row(t!("Resumir la conversación"), does(&me, |room, _, cx| if let Some(id) = room.chat.clone() { let done = room.desk.compact(&id); room.say(done, cx); })).icon("fold-vertical").enabled(ready),
    ], face).when(!open, |d| d.says(words.clone(), "")).aria_label(SharedString::from(words)))
}
/// Orange with a fifth left and red when it is about to end.
fn level(part: f32) -> Option<Hsla> { if part >= 0.95 { Some(rgb(0xff453a).into()) } else if part >= 0.8 { Some(rgb(0xff9f0a).into()) } else { None } }
fn thousands(n: u64) -> String { if n >= 1_000_000 { { let text = format!("{:.1} M", n as f64 / 1e6).replace(".0 M", " M"); if bruh_lang::now() == bruh_lang::Lang::Es { text.replace('.', ",") } else { text } } } else if n >= 1000 { format!("{} k", (n + 500) / 1000) } else { n.to_string() } }
/// A stroke that goes round from twelve.
fn ring(b: Bounds<Pixels>, part: f32, ink: Hsla, window: &mut Window) {
    if part <= 0.004 { return; }
    let (mid, radius) = (b.center(), f32::from(b.size.width) / 2.0 - 1.0);
    let at = |t: f32| { let a = t * std::f32::consts::TAU - std::f32::consts::FRAC_PI_2; mid + point(px(radius * a.cos()), px(radius * a.sin())) };
    let mut path = PathBuilder::stroke(px(2.0));
    let steps = (part * 48.0).ceil().max(2.0) as usize;
    path.move_to(at(0.0));
    for step in 1..=steps { path.line_to(at(part * step as f32 / steps as f32)); }
    if part >= 1.0 { path.close(); }
    if let Ok(path) = path.build() { window.paint_path(path, ink); }
}

#[cfg(test)]
mod memory_tests {
    use bruh_core::model::Access;
    #[test]
    fn access_modes_use_expected_symbols() {
        assert_eq!(super::symbol_of(Access::Ask), "hand");
        assert_eq!(super::symbol_of(Access::Auto), "circle-check");
        assert_eq!(super::symbol_of(Access::Full), "shield-alert");
        assert_eq!(super::symbol_of(Access::Plan), "clipboard-list");
        assert_eq!(super::symbol_of(Access::Read), "glasses");
    }
    #[test]
    fn it_warns_when_little_is_left() {
        assert!(super::level(0.79).is_none() && super::level(0.8).is_some() && super::level(0.8) != super::level(0.95));
        assert_eq!((super::thousands(840), super::thousands(123_600), super::thousands(1_000_000), super::thousands(1_250_000)), ("840".into(), "124 k".into(), "1 M".into(), "1,2 M".into()));
    }
}
