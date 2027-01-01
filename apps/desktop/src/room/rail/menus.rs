//! The menus of the bar, with the pieces of `typing::menu`: what `Rail.swift` and `RailLines.swift` offer at their buttons and
//! with the right button, and carrying a conversation with the pointer to order it, pin it or mark it as done.
use super::*;
use crate::{sides::marks::{By, Since}, speech::tip::{Edge, tip}, typing::menu::{self, Entry as Item}};

/// A row of a menu that does something in the room.
fn does(words: impl Into<SharedString>, me: &WeakEntity<Room>, act: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> Item {
    let me = me.clone();
    Item::row(words, move |window, cx| { let _ = me.update(cx, |room, cx| { act(room, window, cx); cx.notify(); }); })
}

fn since_entries(now: Since, me: &WeakEntity<Room>) -> Vec<Item> {
    let one = |to: Since| does(to.name(), me, move |room, _, _| { room.parts.sides.marks.since = to; room.parts.sides.keep(); }).on(now == to);
    std::iter::once(Item::header(t!("Desde"))).chain(Since::EVERY.map(one)).collect()
}

/// A button of the bar that opens a menu, with its name under the pointer.
fn opens(id: impl Into<SharedString>, words: impl Into<SharedString>, edge: Edge, side: f32, down: bool, face: impl IntoElement, entries: impl Fn(&mut Window, &mut App) -> Vec<Item> + 'static, cx: &App) -> AnyElement {
    let (id, l) = (id.into(), Look::of(cx));
    let button = menu::trigger(id.clone(), down, entries, div().size(px(side)).flex().items_center().justify_center().child(face))
        .rounded_full().cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.07))).active(|s| s.opacity(0.82));
    tip(SharedString::from(format!("tip {id}")), words).edge(edge).child(button).into_any_element()
}

/// The three dots of the name of a part.
pub(super) fn more(id: &'static str, entries: impl Fn(&mut Window, &mut App) -> Vec<Item> + 'static, cx: &App) -> AnyElement {
    opens(id, t!("Más"), Edge::Trailing, 28.0, false, glyph("ellipsis", 14.0, Look::of(cx).soft), entries, cx)
}

impl Room {
    pub(super) fn header_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.order_entries(cx);
        more("rail-more", entries, cx)
    }
    /// How the bar is laid out and ordered.
    fn order_entries(&self, cx: &mut Context<Self>) -> impl Fn(&mut Window, &mut App) -> Vec<Item> + 'static + use<> {
        let me = cx.entity().downgrade();
        let marks = &self.parts.sides.marks;
        let (flat, by, since) = (marks.flat, marks.by, marks.since);
        move |_, _| {
            let laid = |words: &'static str, to: bool| does(words, &me, move |room, _, _| { room.parts.sides.marks.gather(to); room.parts.sides.keep(); }).on(flat == to);
            let order = |words: &'static str, to: By| does(words, &me, move |room, _, _| { room.parts.sides.marks.by = to; room.parts.sides.keep(); }).on(by == to);
            let mut all = vec![
                Item::header(t!("Organizar")),
                laid(t!("En secciones"), false).sf("folder", "folder"),
                laid(t!("Todo en una lista"), true).sf("list.bullet", "list"),
                Item::line(),
                Item::header(t!("Ordenar")),
                order(t!("Recientes"), By::Recent).sf("clock.arrow.circlepath", "rotate-ccw-clock"),
                order(t!("Por fecha"), By::Date).sf("calendar", "calendar"),
                order(t!("Por estado"), By::State).sf("circle.dotted.circle", "circle-dot-dashed"),
                Item::line(),
            ];
            // With the halves, the time is chosen at the name of the chats, which are the ones it is for.
            if flat { all.extend(since_entries(since, &me)); all.push(Item::line()); }
            all.push(does(t!("Ver archivadas"), &me, |room, window, cx| crate::stage::open(room, crate::stage::Page::Archived, window, cx)).sf("archivebox", "archive"));
            all
        }
    }
    /// How far back the chats go.
    pub(super) fn since_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let (me, since, l) = (cx.entity().downgrade(), self.parts.sides.marks.since, Look::of(cx));
        let ink = if since == Since::All { l.ink.opacity(0.82) } else { l.ink };
        opens("rail-since", t!("Desde"), Edge::Trailing, 30.0, true, glyph("list-filter", 18.0, ink), move |_, _| since_entries(since, &me), cx)
    }
    pub(super) fn filter_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let entries = self.order_entries(cx);
        opens("rail-order", t!("Organizar"), Edge::Trailing, 30.0, true, glyph("list-filter", 18.0, Look::of(cx).ink.opacity(0.82)), entries, cx)
    }
    /// The ways of having one more workspace.
    pub(super) fn spaces_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        opens("rail-space-add", t!("Añadir proyecto"), Edge::Trailing, 30.0, true, glyph("folder-plus", 18.0, Look::of(cx).ink.opacity(0.82)), move |_, _| {
            let mut all = vec![does(t!("Elegir carpeta…"), &me, |_, _, cx| super::spaces::choose(None, cx)).sf("folder", "folder-open").roomy()];
            all.extend(crate::newproject::entries(&me));
            all
        }, cx)
    }
    pub(crate) fn crew_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        more("crew-more", move |_, _| vec![does(t!("Ver todos"), &me, |room, window, cx| room.show_agents(window, cx)).sf("person.2", "users"), does(t!("Nuevo agente…"), &me, |room, window, cx| room.create_agent(window, cx)).sf("plus", "plus"), does(t!("Nuevo grupo…"), &me, crate::crew::bands::create).sf("person.2", "users")], cx)
    }
    pub(crate) fn boards_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        more("boards-more", move |_, _| vec![does(t!("Abrir el último"), &me, crate::canvas::open_last).sf("clock.arrow.circlepath", "rotate-ccw-clock"), does(t!("Lienzo nuevo"), &me, |room, window, cx| room.new_canvas(window, cx)).sf("square.on.circle", "shapes")], cx)
    }
    /// Whose Bruh this is: its settings and the places of them one goes to most, plus any recent inactivity auto-archive notice.
    pub(super) fn me_menu(&self, face: impl IntoElement, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        let owner: SharedString = crate::owner::name().into();
        let auto_count = crate::archive::auto_count(self);
        opens("me", owner.clone(), Edge::Leading, 34.0, false, face, move |_, _| {
            let page = |words: &'static str, to: settings::Page| does(words, &me, move |room, window, cx| room.configure(Some(to), window, cx));
            let mut all = vec![Item::header(owner.clone())];
            if auto_count > 0 {
                let label = if auto_count == 1 {
                    t!("1 conversación archivada").to_owned()
                } else {
                    tf!("{n} conversaciones archivadas", n = auto_count)
                };
                all.push(does(label, &me, |room, _, cx| crate::archive::open_auto_notice(room, cx)).sf("archivebox", "archive"));
                all.push(Item::line());
            }
            all.push(does(t!("Ajustes…"), &me, |room, window, cx| room.configure(None, window, cx)).sf("gearshape", "settings").key(","));
            all.push(does(t!("Uso"), &me, |room, window, cx| crate::stage::open(room, crate::stage::Page::Usage, window, cx)).sf("gauge.with.dots.needle.50percent", "gauge"));
            all.push(Item::line());
            all.push(page(t!("Cuentas y modelos…"), settings::Page::Accounts).sf("person.crop.circle", "circle-user-round"));
            all.push(page(t!("Permisos y memoria…"), settings::Page::Trust).sf("checkmark.shield", "shield-check"));
            all.push(page(t!("Aspecto de Bruh…"), settings::Page::Avatar).sf("face.smiling", "face-slightly-smiling"));
            all
        }, cx)
    }
    /// What else can be done with a project: see its folder, or take an empty one out of the bar.
    pub(super) fn project_more(&self, path: String, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        // Only one with nothing in it leaves the bar: the others are there for their conversations.
        let bare = self.desk.read(|s| s.prefs.spaces.contains(&path) && !s.talks().any(|c| c.project.as_ref() == Some(&path)));
        opens(format!("n{path}"), t!("Más"), Edge::Trailing, 22.0, true, glyph("ellipsis", 14.0, Look::of(cx).soft), move |_, _| {
            let (show, gone) = (path.clone(), path.clone());
            let reveal = Item::row(if cfg!(windows) { t!("Mostrar en el Explorador") } else { t!("Mostrar en Finder") }, move |_, cx| cx.reveal_path(std::path::Path::new(&show)));
            let mut all = vec![if cfg!(target_os = "macos") { reveal.logo(crate::links::mark("Finder")) } else { reveal.sf("folder", "folder-open") }];
            if bare { all.push(does(t!("Quitar de la barra"), &me, move |room, _, _| { room.desk.drop_space(&gone); if room.new.project.as_ref() == Some(&gone) { room.new.project = None; } }).sf("minus", "minus")); }
            all
        }, cx)
    }
    /// What the right button offers on a conversation, at the pointer.
    pub(super) fn chat_menu(&mut self, id: &str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.chat_entries(id, false, cx);
        menu::open(all, Bounds::new(point(at.x, at.y - px(menu::GAP)), size(px(0.0), px(0.0))), true, window, cx);
    }
    /// What can be done with a conversation. From its title (`title`), also what is done with the one that is open.
    fn chat_entries(&mut self, id: &str, title: bool, cx: &mut Context<Self>) -> Vec<Item> {
        let mut all = vec![];
        if self.parts.stage.roomy() && self.parts.stage.view() == crate::stage::View::Chat {
            use crate::room::divide::Edge as Split;
            let me = cx.weak_entity();
            let can_split = self.chat.is_some() || self.desk.read(|s| s.talks().next().is_some());
            for (edge, icon) in [(Split::Bottom, "split-bottom"), (Split::Right, "split-right")] {
                let target = (!title).then(|| id.to_owned());
                all.push(does(edge.name(), &me, move |room, _, cx| room.divide(target.as_deref(), edge, cx)).icon(icon).enabled(can_split));
            }
            if title {
                if self.divided() { all.push(does(t!("Cerrar división"), &me, |room, _, cx| room.join(cx)).icon("x")); }
                all.push(does(t!("Novedades"), &me, |room, _, cx| crate::scenery::reopen_news(room, cx)).icon("megaphone"));
            }
        }
        let Some(e) = self.entries("").into_iter().find(|e| e.id == id) else { return all };
        let me = cx.entity().downgrade();
        let working = e.status == Status::Working;
        let id = e.id.clone();
        let with = |words: &'static str, act: fn(&mut Room, &str, &mut Window, &mut Context<Room>)| { let id = id.clone(); does(words, &me, move |room, window, cx| act(room, &id, window, cx)) };
        if !all.is_empty() { all.push(Item::line()); }
        if e.band { all.push(with(t!("Editar grupo…"), crate::crew::bands::edit).sf("slider.horizontal.3", "sliders-horizontal")); }
        if title {
            if let Some(folder) = self.current().and_then(|c| c.copy.map(|c| c.root).or(c.project)).map(std::path::PathBuf::from) {
                all.push(Item::more(t!("Abrir en"), vec![
                    if cfg!(target_os = "macos") { does(t!("Finder"), &me, move |_, _, cx| cx.reveal_path(&folder)).logo(crate::links::mark("Finder")) } else { does(t!("Explorador"), &me, move |_, _, cx| cx.reveal_path(&folder)).sf("folder", "folder-open") },
                    does(t!("Terminal"), &me, |room, _, cx| room.open_terminal(cx)).sf("terminal", "terminal"),
                ]).sf("arrow.up.forward.app", "external-link"));
                all.push(Item::line());
            }
        }
        all.push((if title { with(t!("Cambiar nombre"), |room, id, window, cx| { room.rename_start(id, window, cx); room.parts.sides.heading = true; }) } else { with(t!("Cambiar nombre"), |room, id, window, cx| room.rename_start(id, window, cx)) }).sf("pencil", "pencil"));
        all.push(if e.pinned { with(t!("Desanclar"), |room, id, _, cx| room.pin(id, cx)).sf("pin.slash", "pin-off") } else { with(t!("Anclar arriba"), |room, id, _, cx| room.pin(id, cx)).sf("pin", "pin") });
        if matches!(e.status, Status::Idle) {
            all.push(with(t!("Marcar como no leída"), |room, id, _, _| {
                if room.chat.as_deref() == Some(id) { room.parts.sides.unread = Some(id.into()); }
                room.desk.edit(id, |c| c.news = true);
            }).sf("message.badge", "message-circle-more"));
        }
        // With no folder it can be given one at any moment, also the open one: from there on it is of that workspace.
        if e.project.is_none() && e.of.is_none() && !e.alone {
            let mut inside: Vec<Item> = self.desk.read(|s| s.prefs.projects.clone()).into_iter().map(|to| { let id = id.clone(); does(list::place(Some(&to)), &me, move |room, _, cx| { let done = room.desk.enter_space(&id, &to, room.new.apart); room.say(done, cx); }).sf("folder", "folder") }).collect();
            if !inside.is_empty() { inside.push(Item::line()); }
            inside.push(with(t!("Elegir carpeta…"), |_, id, _, cx| super::spaces::choose(Some(id.into()), cx)).sf("folder", "folder-open"));
            inside.push(with(t!("Crear uno con sus archivos"), |room, id, _, cx| super::spaces::grow(room, id, cx)).sf("folder.badge.plus", "folder-plus"));
            all.push(Item::more(t!("Convertir en proyecto"), inside).sf("folder", "folder").enabled(!working));
            let shelf = self.desk.shelf(&id);
            if shelf.read_dir().is_ok_and(|mut all| all.next().is_some()) { all.push(does(t!("Ver sus archivos"), &me, move |_, _, cx| cx.reveal_path(&shelf)).sf("folder", "folder-open")); }
        } else if self.chat.as_ref() != Some(&id) {
            let places: Vec<Option<String>> = std::iter::once(None).chain(self.desk.read(|s| s.prefs.projects.clone()).into_iter().map(Some)).filter(|p| *p != e.project).collect();
            if !places.is_empty() {
                let inside = places.into_iter().map(|to| { let id = id.clone(); does(list::place(to.as_deref()), &me, move |room, _, _| room.carry(&id, None, to.as_deref())) }).collect();
                all.push(Item::more(t!("Mover a"), inside).sf("folder", "folder"));
            }
        }
        if title {
            let ready = !self.live();
            // From its last answer, as its own button does.
            if let Some(item) = self.current().and_then(|c| c.items.iter().rev().find(|i| !i.mine && i.client.is_some()).map(|i| i.id.clone())) {
                let id = id.clone();
                all.push(does(t!("Bifurcar"), &me, move |room, window, cx| room.fork_from(&id, &item, window, cx)).sf("arrow.triangle.branch", "git-fork").enabled(ready));
            }
            all.push(Item::line());
            all.push(Item::more(t!("Modo de permisos"), {
                let now = chat_access(self);
                crate::typing::additions::levels(&me, if now.looks() { self.level() } else { now }, now == Access::Plan)
            }).sf("checkmark.shield", "shield-check"));
            all.push(with(t!("Resumir la conversación"), |room, id, _, cx| { let done = room.desk.compact(id); room.say(done, cx); }).sf("rectangle.compress.vertical", "fold-vertical").enabled(ready));
            if !working { all.push(Item::line()); }
        }
        if !working {
            if title {
                all.push(with(t!("Archivar"), |room, id, window, cx| { room.archive_chat(id, false, window, cx); }).sf("archivebox", "archive"));
                // Here the question is its own menu: the bar, where it is asked otherwise, may be closed.
                all.push(Item::more(t!("Borrar"), vec![Item::header(t!("No se puede deshacer")), with(t!("Borrar conversación"), |room, id, window, cx| room.start_erase(id, window, cx)).sf("trash", "trash")]).sf("trash", "trash"));
            } else {
                all.push(Item::line());
                all.push(with(t!("Archivar"), |room, id, window, cx| { room.archive_chat(id, false, window, cx); }).sf("archivebox", "archive"));
                all.push(with(t!("Borrar…"), |room, id, _, _| room.parts.sides.erasing = Some(id.into())).sf("trash", "trash"));
            }
        }
        all
    }
    /// The three dots beside the title of the open conversation.
    pub(crate) fn title_menu(&self, id: &str, cx: &mut Context<Self>) -> AnyElement {
        let (me, id) = (cx.entity().downgrade(), id.to_owned());
        let l = Look::of(cx);
        let face = div().size(px(26.0)).flex().items_center().justify_center().child(glyph("ellipsis", 14.0, l.soft));
        let button = menu::trigger_genie("title-more", self.parts.card.menus.clone(), move |_, cx| {
            me.update(cx, |room, cx| room.chat_entries(&id, true, cx)).unwrap_or_default()
        }, face).rounded_full().cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.07))).active(|s| s.opacity(0.82));
        tip("tip title-more", t!("Más")).edge(Edge::Center).child(button).into_any_element()
    }
}
/// What the open conversation may do now, as the button by its field says.
fn chat_access(room: &Room) -> Access { room.of(|c| c.access).unwrap_or(room.new.access) }
