//! What makes of the list of results a place to keep them in order: choosing several, putting them in folders with a name and a
//! colour, and erasing them. What there is and where is told by `bruh_core::folders`; here is only how it is asked for.
use super::{piece::PAD, *};
use crate::feel::{follow, smooth, snappy};
use bruh_core::{desk::Fate, folders::{self, COLORS, Folder}, versions::{Notes, Piece, Sort}};
use bruh_ui::components::Tone;
use gpui_component::input::{InputEvent, InputState};

#[derive(Default)]
pub(super) struct Keeper {
    pub folders: Rc<Vec<Folder>>,
    /// The results that are chosen, by their keys, and the one a stretch is counted from.
    pub picked: HashSet<String>, from: Option<String>,
    /// How many the bar said, for while it leaves.
    said: usize,
    /// Where the name of a folder is written, and the ones it is for: more than one when it was made of several formats.
    field: Option<Entity<InputState>>, naming: Vec<String>,
    asks: Option<Asks>,
}
/// What is about to be erased, until it is said yes or no.
struct Asks { keys: Vec<String>, name: String, fate: Fate }
impl Keeper {
    pub fn picking(&self) -> bool { !self.picked.is_empty() }
    pub fn has(&self, p: &Piece) -> bool { self.picked.contains(p.key()) }
    pub fn asking(&self) -> bool { self.asks.is_some() }
    /// Another conversation is in front: what was half done here is let go.
    pub fn leave(&mut self) { self.picked.clear(); self.naming.clear(); (self.from, self.asks) = (None, None); }
    /// Only what is still in the list can be chosen.
    pub fn follow(&mut self, pieces: &[Piece]) { self.picked.retain(|k| pieces.iter().any(|p| p.key() == k)); }
}
pub(super) fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    let field = cx.new(|cx| InputState::new(window, cx).placeholder(t!("Nombre")));
    // A name is kept with Enter and also on leaving its field.
    cx.subscribe(&field, |room, _, e: &InputEvent, cx| if matches!(e, InputEvent::PressEnter { .. } | InputEvent::Blur) { written(room, cx) }).detach();
    room.parts.outputs.keep.field = Some(field);
}
/// Keeps the name that was being written.
fn written(room: &mut Room, cx: &mut Context<Room>) {
    let ids = std::mem::take(&mut room.parts.outputs.keep.naming);
    let Some(field) = room.parts.outputs.keep.field.clone().filter(|_| !ids.is_empty()) else { return };
    let name = field.read(cx).value().to_string();
    change(room, &[], |n, _| for id in &ids { n.call(id, &name) }, cx);
}

// MARK: What is done

/// Changes the folders and shows them at once, without waiting for the news of the engine.
fn change<T: Default>(room: &mut Room, keys: &[String], how: impl FnOnce(&mut Notes, &[&Piece]) -> T, cx: &mut Context<Room>) -> T {
    let Some(chat) = room.chat.clone() else { return T::default() };
    let out = room.desk.arrange(&chat, keys, how);
    room.parts.outputs.keep.folders = Rc::new(room.desk.folders(&chat));
    cx.notify();
    out
}
/// A click on a result, by its last version and by its key: it opens, unless some are being chosen or a key says that this one is.
pub(super) fn pressed(room: &mut Room, last: &str, key: &str, keys: Modifiers, cx: &mut Context<Room>) {
    if keys.shift || keys.secondary(cx) || room.parts.outputs.keep.picking() { pick(room, key, keys.shift, cx) } else { piece::open(room, last, cx) }
}
/// Chooses it or lets go of it. With `stretch`, also all from the last one touched, if both are of the same format.
pub(super) fn pick(room: &mut Room, key: &str, stretch: bool, cx: &mut Context<Room>) {
    let s = &mut room.parts.outputs;
    let Some(sort) = s.of(key).map(|(p, _)| p.sort) else { return };
    let run = s.keep.from.clone().filter(|_| stretch && s.keep.picking()).map(|from| folders::span(&shelf::order(s, sort), &from, key)).unwrap_or_default();
    if !run.is_empty() { s.keep.picked.extend(run); return cx.notify(); }
    if !s.keep.picked.remove(key) { s.keep.picked.insert(key.into()); }
    s.keep.from = Some(key.into());
    cx.notify();
}
fn drop_all(room: &mut Room, cx: &mut Context<Room>) { let k = &mut room.parts.outputs.keep; k.picked.clear(); k.from = None; cx.notify(); }
/// Escape: the question first, then what is chosen. `true` when there was something of this.
pub(super) fn escape(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let listed = room.side == Some(Side::File) && room.parts.outputs.open.is_none() && room.parts.outputs.file.is_none();
    if room.parts.outputs.keep.asks.take().is_some() { cx.notify(); return true; }
    if !listed || !room.parts.outputs.keep.picking() { return false; }
    drop_all(room, cx);
    true
}
fn put(room: &mut Room, keys: &[String], folder: Option<&str>, cx: &mut Context<Room>) {
    change(room, keys, |n, those| n.put(those, folder), cx);
    drop_all(room, cx);
}
/// A new folder with them, ready for its name to be written.
fn gather(room: &mut Room, keys: &[String], window: &mut Window, cx: &mut Context<Room>) {
    let made = change(room, keys, |n, those| n.gather(those, t!("Carpeta")), cx);
    drop_all(room, cx);
    // It goes before the others, which may be far up from where they were chosen.
    let s = &room.parts.outputs;
    if let Some(at) = made.first().and_then(|id| s.keep.folders.iter().find(|f| f.id == *id)).and_then(|f| shelf::groups(s).iter().position(|g| *g == f.sort)) { s.shelf.scroll_to_item(at); }
    name(room, made, true, window, cx);
}
/// Opens the field over its name. A new one starts empty over the name it already has, which stays if nothing is written.
fn name(room: &mut Room, ids: Vec<String>, new: bool, window: &mut Window, cx: &mut Context<Room>) {
    let k = &mut room.parts.outputs.keep;
    let (Some(field), Some(now)) = (k.field.clone(), ids.first().and_then(|id| k.folders.iter().find(|f| f.id == *id)).map(|f| f.name.clone())) else { return };
    k.naming = ids;
    field.update(cx, |f, cx| {
        f.set_placeholder(now.clone(), window, cx);
        f.set_value(if new { String::new() } else { now }, window, cx);
        f.focus(window, cx);
    });
    cx.notify();
}
/// Asks before erasing. Which files are still there is read away from the window.
pub(super) fn ask(room: &mut Room, keys: Vec<String>, cx: &mut Context<Room>) {
    let Some(chat) = room.chat.clone() else { return };
    let name = keys.first().and_then(|k| room.parts.outputs.of(k)).map(|(p, _)| p.name()).unwrap_or_default();
    let (desk, of, those) = (room.desk.clone(), chat.clone(), keys.clone());
    let fate = cx.background_spawn(async move { desk.fate(&of, &those) });
    cx.spawn(async move |this, cx| {
        let fate = fate.await;
        let _ = this.update(cx, |room, cx| if fate.all > 0 && room.chat.as_ref() == Some(&chat) { room.parts.outputs.keep.asks = Some(Asks { keys, name, fate }); cx.notify(); });
    }).detach();
}
/// To the trash of the system. A script of the puppet has one of its own, so that looking at the window never fills the user's.
fn trash(home: &Path, path: &Path) -> Result<(), String> {
    #[cfg(feature = "puppet")]
    if std::env::var_os("BRUH_SCRIPT").is_some() {
        let to = home.join("papelera");
        return std::fs::create_dir_all(&to).and_then(|_| std::fs::rename(path, to.join(path.file_name().unwrap_or_default()))).map_err(|e| e.to_string());
    }
    let _ = home;
    bruh_system::logins::to_trash(path)
}
fn erase(room: &mut Room, cx: &mut Context<Room>) {
    let (Some(chat), Some(asks)) = (room.chat.clone(), room.parts.outputs.keep.asks.take()) else { return };
    cx.notify();
    let (desk, of) = (room.desk.clone(), chat.clone());
    let done = cx.background_spawn(async move { let home = PathBuf::from(&desk.home); desk.discard(&of, &asks.keys, &|p| trash(&home, p)) });
    cx.spawn(async move |this, cx| {
        let done = done.await;
        let _ = this.update(cx, |room, cx| {
            match done {
                Err(why) => room.notice = Some(why),
                Ok(done) => {
                    if done.count > 0 { room.body.chimes.play(bruh_system::chime::Chime::Erase); }
                    if done.failed.is_some() { room.notice = done.failed; }
                    if room.chat.as_ref() == Some(&chat) { drop_all(room, cx); gone(room, &chat, &done.files, cx); }
                }
            }
            cx.notify();
        });
    }).detach();
}
/// Its tab goes with it, and what was being looked at gives way to the list.
fn gone(room: &mut Room, chat: &str, files: &[PathBuf], cx: &mut Context<Room>) {
    let pieces = room.desk.pieces(chat);
    let s = &mut room.parts.outputs;
    s.pieces = Rc::new(pieces);
    s.tabs.retain(|t| !files.contains(t));
    let looked = s.file.as_ref().is_some_and(|f| files.contains(f)) || s.open.as_ref().is_some_and(|o| s.of(&o.key).is_none());
    if looked && room.side == Some(Side::File) { s.open = None; leave(room, cx); }
}

// MARK: What can be done with them

/// The colour of a folder, light enough by night and dark enough by day to be told apart on the page. None is the ink of the text.
fn paint(color: &str, l: Look) -> Option<Hsla> {
    const DAY: [u32; 8] = [0xd6362b, 0xd0660a, 0xa67c00, 0x2b8a3e, 0x0f8580, 0x2f6fdb, 0x7a48d8, 0xcc2f7b];
    const NIGHT: [u32; 8] = [0xff6f66, 0xffa04d, 0xf2cd4b, 0x66d17f, 0x4fcfc6, 0x6fb0ff, 0xb793ff, 0xff8abf];
    let at = COLORS.iter().position(|c| *c == color)?;
    Some(rgb(if l.paper.l < 0.5 { NIGHT[at] } else { DAY[at] }).into())
}
fn called(color: &str) -> &'static str {
    match color { "red" => t!("Rojo"), "orange" => t!("Naranja"), "yellow" => t!("Amarillo"), "green" => t!("Verde"), "teal" => t!("Turquesa"), "blue" => t!("Azul"), "purple" => t!("Morado"), "pink" => t!("Rosa"), _ => t!("Sin color") }
}
pub(super) fn sign(color: &str, size: f32, l: Look) -> impl IntoElement + use<> { glyph("folder-fill", size, paint(color, l).unwrap_or(l.soft)) }

/// Where those can go: the folders of their format, a new one, or out of the one they are in.
fn places(room: &Room, keys: &[String], cx: &mut Context<Room>) -> Vec<Entry> {
    let s = &room.parts.outputs;
    let those: Vec<&Piece> = keys.iter().filter_map(|k| s.of(k)).map(|(p, _)| p).collect();
    let one = those.first().map(|p| p.sort).filter(|sort| those.iter().all(|p| p.sort == *sort));
    let me = cx.weak_entity();
    let mut all: Vec<Entry> = s.keep.folders.iter().filter(|f| Some(f.sort) == one).map(|f| {
        let (me, keys, id, color, within) = (me.clone(), keys.to_vec(), f.id.clone(), f.color.clone(), those.iter().all(|p| f.has(p)));
        Entry::row(f.name.clone(), move |_, cx| { let _ = me.update(cx, |room, cx| put(room, &keys, Some(&id), cx)); }).picture(move |_, cx| sign(&color, 17.0, Look::of(cx)).into_any_element()).on(within)
    }).collect();
    if !all.is_empty() { all.push(Entry::line()); }
    let (new, those_new) = (me.clone(), keys.to_vec());
    all.push(Entry::row(if one.is_some() { t!("Carpeta nueva") } else { t!("Carpeta nueva en cada formato") }, move |window, cx| { let _ = new.update(cx, |room, cx| gather(room, &those_new, window, cx)); }).icon("folder-plus"));
    if those.iter().any(|p| s.keep.folders.iter().any(|f| f.has(p))) {
        let keys = keys.to_vec();
        all.push(Entry::row(t!("Sacar de la carpeta"), move |_, cx| { let _ = me.update(cx, |room, cx| put(room, &keys, None, cx)); }).icon("folder-dashed"));
    }
    all
}
/// What goes at the end of the menu of a result.
pub(super) fn entries(room: &Room, keys: Vec<String>, cx: &mut Context<Room>) -> Vec<Entry> {
    let (me, busy) = (cx.weak_entity(), room.live());
    vec![Entry::more(t!("Mover a una carpeta"), places(room, &keys, cx)).icon("folder"),
        Entry::row(t!("Borrar"), move |_, cx| { let _ = me.update(cx, |room, cx| ask(room, keys.clone(), cx)); }).icon("trash").danger(true).enabled(!busy)]
}
/// The menu of a result that is chosen along with others is of all of them.
pub(super) fn chosen_menu(room: &Room, key: &str, cx: &mut Context<Room>) -> Option<Vec<Entry>> {
    let k = &room.parts.outputs.keep;
    if k.picked.len() < 2 || !room.parts.outputs.of(key).is_some_and(|(p, _)| k.has(p)) { return None; }
    let mut all = vec![Entry::header(tf!("{n} elegidos", n = k.picked.len()))];
    all.extend(entries(room, chosen(room), cx));
    Some(all)
}
/// In the order of the list, so that a folder made of them says the same of any of them.
fn chosen(room: &Room) -> Vec<String> { let s = &room.parts.outputs; s.pieces.iter().filter(|p| s.keep.has(p)).map(|p| p.key().to_owned()).collect() }
pub(super) fn folder_menu(room: &mut Room, id: &str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Room>) {
    let Some(f) = room.parts.outputs.keep.folders.iter().find(|f| f.id == id).cloned() else { return };
    let me = cx.weak_entity();
    let colors = COLORS.into_iter().chain([""]).map(|color| {
        let (me, id) = (me.clone(), f.id.clone());
        // One that this version does not know shows as none, and is only lost if another is chosen.
        let on = f.color == color || color.is_empty() && !COLORS.contains(&f.color.as_str());
        Entry::row(called(color), move |_, cx| { let _ = me.update(cx, |room, cx| change(room, &[], |n, _| n.paint(&id, color), cx)); }).picture(move |_, cx| sign(color, 17.0, Look::of(cx)).into_any_element()).on(on)
    }).collect();
    let (a, b, names, goes) = (me.clone(), me.clone(), f.id.clone(), f.id.clone());
    let all = vec![
        Entry::row(t!("Cambiar nombre"), move |window, cx| { let _ = a.update(cx, |room, cx| name(room, vec![names.clone()], false, window, cx)); }).icon("pencil"),
        Entry::more(t!("Color"), colors).icon("palette"),
        Entry::line(),
        Entry::row(t!("Deshacer la carpeta"), move |_, cx| { let _ = b.update(cx, |room, cx| change(room, &[], |n, _| n.undo(&goes), cx)); }).icon("folder-dashed").note(t!("Los resultados se quedan")),
    ];
    menu::open(all, Bounds::new(at, size(px(1.0), px(1.0))), true, window, cx);
}

// MARK: Carried with the pointer

/// The results that are carried to a folder, and what goes under the pointer meanwhile.
#[derive(Clone)]
pub(super) struct Held { keys: Vec<String>, sort: Sort, name: SharedString }
impl Render for Held {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        div().relative().h(px(28.0)).max_w(px(224.0)).px(px(10.0)).flex().items_center().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(l.ink)
            .child(crate::frost::frosted(14.0, 0.0, l.paper.l < 0.5, vec![])).child(div().relative().truncate().child(self.name.clone()))
    }
}
/// One that is chosen takes with it the others of its format.
pub(super) fn held(s: &State, p: &Piece) -> Held {
    let mut keys: Vec<String> = if s.keep.has(p) { s.pieces.iter().filter(|o| o.sort == p.sort && s.keep.has(o)).map(|o| o.key().to_owned()).collect() } else { vec![] };
    if keys.is_empty() { keys.push(p.key().into()); }
    let name = if keys.len() > 1 { tf!("{n} elegidos", n = keys.len()) } else { p.name() };
    Held { keys, sort: p.sort, name: name.into() }
}
/// A place that takes what is carried, if it is of its format.
pub(super) fn takes(what: Stateful<Div>, sort: Sort, folder: Option<String>, l: Look, cx: &mut Context<Room>) -> Stateful<Div> {
    what.can_drop(move |held, _, _| held.downcast_ref::<Held>().is_some_and(|h| h.sort == sort))
        .drag_over::<Held>(move |s, held, _, _| if held.sort == sort { s.bg(l.ink.opacity(0.1)) } else { s })
        .on_drop(cx.listener(move |room, held: &Held, _, cx| put(room, &held.keys, folder.as_deref(), cx)))
}

// MARK: How it is seen

/// The round mark of what is chosen. Over a picture it has its own ground, as what is under it may be of any colour.
pub(super) fn mark(room: &Room, p: &Piece, over: bool, group: SharedString, l: Look, cx: &mut Context<Room>) -> AnyElement {
    let (on, picking, key) = (room.parts.outputs.keep.has(p), room.parts.outputs.keep.picking(), p.key().to_owned());
    crate::feel::tap(SharedString::from(format!("pick {key}")), move |press, _, _| {
        let side = 20.0 * press.scale;
        let sign = |ink: Hsla| glyph("check", 12.0 * press.scale, ink);
        match (on, over) {
            (true, true) => div().size(px(side)).rounded_full().bg(white()).shadow(vec![shadow(0.5, 2.0, 0.5)]).flex().items_center().justify_center().child(sign(black())),
            (true, false) => div().size(px(side)).rounded_full().bg(l.ink).flex().items_center().justify_center().child(sign(l.paper)),
            (false, true) => files::glass_face(side, 0.3 + 0.15 * press.light).child(div().absolute().inset_0().rounded_full().border(px(1.5)).border_color(white().opacity(0.9))),
            (false, false) => div().size(px(side)).rounded_full().border(px(1.5)).border_color(l.ink.opacity(0.3 + 0.3 * press.light)),
        }
    }).size(px(26.0)).when(!picking, |d| d.opacity(0.0).group_hover(group, |s| s.opacity(1.0))).aria_label(if on { t!("Quitar de lo elegido") } else { t!("Elegir") })
        .on_click(cx.listener(move |room, e: &ClickEvent, _, cx| { cx.stop_propagation(); pick(room, &key, e.modifiers().shift, cx) })).into_any_element()
}
/// The line of a folder: its sign in its colour, its name and how many it holds.
pub(super) fn head(room: &Room, f: &Folder, count: usize, l: Look, cx: &mut Context<Room>) -> AnyElement {
    let (k, id) = (&room.parts.outputs.keep, f.id.clone());
    let front = div().size(px(20.0)).flex_none().flex().items_center().justify_center().child(sign(&f.color, 18.0, l));
    let line = |id: SharedString| div().id(id).w_full().h(px(36.0)).pl(px(9.0)).pr(px(6.0)).flex().items_center().gap(px(7.0));
    if k.naming.contains(&id) && let Some(field) = &k.field {
        // A click on a card takes no focus from the field, which would stay open.
        return line(format!("naming {id}").into()).on_mouse_down_out(cx.listener(|room, _, _, cx| written(room, cx))).child(front).child(TextField::new(field, cx).flex_1().min_w_0().h(px(26.0)).px(px(7.0)).words(12.5).font_weight(FontWeight::MEDIUM).label(t!("Nombre de la carpeta"))
            .on_escape(cx.listener(|room, _, _, cx| { room.parts.outputs.keep.naming.clear(); cx.stop_propagation(); cx.notify(); }))).into_any_element();
    }
    let group = SharedString::from(format!("folder {id}"));
    let (turns, asks, more, shut) = (id.clone(), id.clone(), id.clone(), f.shut);
    crate::feel::stir(group.clone(), line(group.clone()).group(group.clone()).cursor_pointer().aria_label(f.name.clone()).child(front)
        .child(div().min_w_0().truncate().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(f.name.clone()))
        .child(div().flex_none().text_size(px(11.0)).text_color(l.soft).child(count.to_string()))
        .child(Chevron::new(format!("c {group}"), !shut).size(9.0).ink(l.soft)).child(div().flex_1())
        .child(round(SharedString::from(format!("more {group}")), "ellipsis", t!("Más opciones"), cx).size(px(26.0)).opacity(0.0).group_hover(group, |s| s.opacity(1.0))
            .on_click(cx.listener(move |room, e: &ClickEvent, window, cx| { cx.stop_propagation(); folder_menu(room, &more, e.position(), window, cx) })))
        .on_click(cx.listener(move |room, _, _, cx| change(room, &[], |n, _| n.fold(&turns, !shut), cx)))
        .on_mouse_down(MouseButton::Right, cx.listener(move |room, e: &MouseDownEvent, window, cx| folder_menu(room, &asks, e.position, window, cx)))).into_any_element()
}
/// What can be done with the chosen ones, over the foot of the list. It comes up with the first and goes down with the last.
pub(super) fn bar(room: &mut Room, wide: f32, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    const FRAME: Frame = Frame { tall: 30.0, corner: Some(9.0), icon: 15.0, edge: false, ..Frame::TOOL };
    let n = room.parts.outputs.keep.picked.len();
    let part = follow("results-bar", if n > 0 { 1.0 } else { 0.0 }, if n > 0 { snappy(0.28) } else { smooth(0.2) }, window, cx);
    if n == 0 && part <= 0.01 { return None; }
    let k = &mut room.parts.outputs.keep;
    if n > 0 { k.said = n; }
    let (l, said, busy) = (Look::of(cx), k.said, room.live());
    let slim = wide < 390.0;
    let act = |id: &'static str, words: &'static str, icon: &'static str| {
        let b = Button::new(id, if slim { "" } else { words }).frame(if slim { Frame { least: 30.0, pad: 0.0, ..FRAME } } else { FRAME }).icon(icon).tone(Tone::Grey).rounded(px(9.0)).aria_label(words);
        if slim { b.says(words, "") } else { b }
    };
    let words = if said == 1 { t!("1 elegido").to_owned() } else { tf!("{n} elegidos", n = said) };
    let moves = act("results-move", t!("Mover a una carpeta"), "folder").on_click(cx.listener(|room, e: &ClickEvent, window, cx| {
        let keys = chosen(room);
        if keys.is_empty() { return; }
        let all = places(room, &keys, cx);
        menu::open(all, Bounds::new(point(e.position().x - px(15.0), e.position().y - px(15.0)), size(px(30.0), px(30.0))), false, window, cx);
    }));
    let erases = act("results-erase", t!("Borrar"), "trash").dim(busy).when(busy, |b| b.says(t!("Espera a que termine o detén la tarea."), "")).when(!busy, |b| b.on_click(cx.listener(|room, _, _, cx| { let keys = chosen(room); if !keys.is_empty() { ask(room, keys, cx) } })));
    let card = div().occlude().relative().h(px(44.0)).pl(px(14.0)).pr(px(7.0)).flex().items_center().gap(px(6.0)).rounded(px(14.0)).border_1().border_color(l.ink.opacity(0.12)).text_color(l.ink)
        .child(crate::frost::frosted(14.0, 1.0, l.paper.l < 0.5, vec![shadow(0.25, 12.0, 4.0)]))
        .child(div().pr(px(6.0)).whitespace_nowrap().text_size(px(12.5)).font_weight(FontWeight::MEDIUM).child(words)).child(moves).child(erases)
        .child(round("results-drop", "x", t!("Quitar la selección"), cx).size(px(28.0)).on_click(cx.listener(|room, _, _, cx| drop_all(room, cx))));
    Some(div().absolute().left_0().right_0().bottom(px(14.0 - 14.0 * (1.0 - part))).opacity(part.clamp(0.0, 1.0)).px(px(PAD)).flex().justify_center().child(card).into_any_element())
}
/// How many and what happens to them, said before anything is touched.
pub(super) fn question(room: &Room, cx: &mut Context<Room>) -> Option<AnyElement> {
    let Asks { name, fate: Fate { all, many, missing }, .. } = room.parts.outputs.keep.asks.as_ref()?;
    let (l, all, many, missing) = (Look::of(cx), *all, *many, *missing);
    let title = if all == 1 { tf!("¿Borrar «{name}»?", name = files::middle(name, 40)) } else { tf!("¿Borrar {n} resultados?", n = all) };
    let mut says: Vec<String> = vec![];
    if missing == all { says.push(if all == 1 { t!("Su archivo ya no está: solo se quita de la lista.") } else { t!("Sus archivos ya no están: solo se quitan de la lista.") }.into()); }
    else {
        says.push(if all == 1 { t!("Su archivo irá a la papelera, de donde puedes recuperarlo.") } else { t!("Sus archivos irán a la papelera, de donde puedes recuperarlos.") }.into());
        if missing > 0 { says.push(if missing == 1 { t!("El archivo de uno ya no está: solo se quita de la lista.").into() } else { tf!("Los archivos de {n} ya no están: solo se quitan de la lista.", n = missing) }); }
    }
    if many > 0 { says.push(if all == 1 { t!("Se borran también sus versiones anteriores.").into() } else if many == 1 { t!("Uno tiene versiones anteriores, que se borran con él.").into() } else { tf!("{n} tienen versiones anteriores, que se borran con ellos.", n = many) }); }
    let red = crate::sides::red(cx);
    let card = sheet(&l).w_full().max_w(px(380.0)).occlude().p(px(16.0)).gap(px(6.0))
        .child(div().text_size(text::LEAD).font_weight(FontWeight::SEMIBOLD).child(title))
        .children(says.into_iter().map(|words| div().text_size(px(12.5)).line_height(px(18.0)).text_color(l.soft).child(words)))
        .child(div().pt(px(10.0)).flex().justify_end().gap(px(8.0))
            .child(button("results-keep", t!("Cancelar"), false, cx).reached(cx).on_click(cx.listener(|room, _, _, cx| { room.parts.outputs.keep.asks = None; cx.notify(); })))
            .child(Button::new("results-yes", if missing == all { t!("Quitar de la lista") } else { t!("Borrar") }).tone(Tone::Fill(red, white())).reached(cx).on_click(cx.listener(|room, _, _, cx| erase(room, cx)))));
    Some(Dialog::new("results-question", card, cx).middle().on_leave(cx.listener(|room, _, _, cx| { room.parts.outputs.keep.asks = None; cx.notify(); })).into_any_element())
}

#[cfg(feature = "puppet")]
pub(super) mod bench;

#[cfg(test)]
mod tests {
    use super::{COLORS, Look, paint};
    use gpui::Rgba;
    /// How different two colours are in light, as WCAG counts it.
    fn apart(a: impl Into<Rgba>, b: impl Into<Rgba>) -> f32 {
        let light = |c: Rgba| { let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }; 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b) };
        let (a, b) = (light(a.into()), light(b.into()));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn every_colour_is_seen_by_day_and_by_night() {
        for l in [Look::new(false), Look::new(true)] {
            for c in COLORS { let seen = paint(c, l).unwrap(); assert!(apart(seen, l.paper) >= 3.0, "{c} {}", apart(seen, l.paper)); }
            assert!(paint("", l).is_none() && paint("gold", l).is_none());
        }
    }
}
