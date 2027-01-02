//! The menus of the bar, with the pieces of `typing::menu`: what `Rail.swift` and `RailLines.swift` offer at their buttons and
//! with the right button, and carrying a conversation with the pointer to order it, pin it or mark it as done.
use super::*;
use crate::{sides::{list::{PrState, SettledFilter}, marks::{By, Density, GroupBy, Since}}, speech::tip::{Edge, tip}, typing::menu::{self, Entry as Item}};

/// A row of a menu that does something in the room.
fn does(words: impl Into<SharedString>, me: &WeakEntity<Room>, act: impl Fn(&mut Room, &mut Window, &mut Context<Room>) + 'static) -> Item {
    let me = me.clone();
    Item::row(words, move |window, cx| { let _ = me.update(cx, |room, cx| { act(room, window, cx); cx.notify(); }); })
}

/// Right-aligned current value + chevron for Capy-style submenu rows (`Projects >`, `Compact >`).
fn value_chevron(value: &'static str) -> impl Fn(&mut Window, &mut App) -> AnyElement + 'static {
    move |_, cx| {
        let l = Look::of(cx);
        div().flex().items_center().gap(px(4.0))
            .child(div().text_size(px(12.0)).text_color(l.soft).child(value))
            .child(icon("chevron-right").size(px(12.0)).text_color(l.soft))
            .into_any_element()
    }
}

/// Colored semantic PR state icon matching Capy's `Filters -> PR status` submenu.
fn pr_dot(pr: PrState) -> impl Fn(&mut Window, &mut App) -> AnyElement + 'static {
    move |_, cx| {
        let l = Look::of(cx);
        let dark = l.paper.l < 0.5;
        let (icon_name, color): (&str, Hsla) = match pr {
            PrState::Ready => ("git-pull-request", l.good),
            PrState::Pending => ("git-pull-request", l.wait),
            PrState::Draft => ("git-pull-request", l.soft),
            PrState::Merged => ("git-merge", rgb(if dark { 0xa371f7 } else { 0x8250df }).into()),
            PrState::Failed => ("shield-alert", l.bad),
            PrState::Closed => ("git-pull-request", l.bad.opacity(0.85)),
            PrState::None => ("git-pull-request", l.faint),
        };
        glyph(icon_name, 14.5, color).into_any_element()
    }
}

fn since_entries(now: Since, me: &WeakEntity<Room>) -> Vec<Item> {
    let one = |to: Since| does(to.name(), me, move |room, _, _| { room.parts.sides.marks.since = to; room.parts.sides.keep(); }).on(now == to);
    Since::EVERY.map(one).into_iter().collect()
}

/// A button of the bar that opens a menu, with its name under the pointer.
fn opens(id: impl Into<SharedString>, words: impl Into<SharedString>, edge: Edge, side: f32, down: bool, face: impl IntoElement, entries: impl Fn(&mut Window, &mut App) -> Vec<Item> + 'static, cx: &App) -> AnyElement {
    let (id, l) = (id.into(), Look::of(cx));
    let button = menu::trigger(id.clone(), down, entries, div().size(px(side)).flex().items_center().justify_center().child(face))
        .rounded(crate::look::corner::BUTTON).cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.07))).active(|s| s.opacity(0.82));
    tip(SharedString::from(format!("tip {id}")), words).edge(edge).child(button).into_any_element()
}

/// The three dots of the name of a part.
pub(super) fn more(id: &'static str, entries: impl Fn(&mut Window, &mut App) -> Vec<Item> + 'static, cx: &App) -> AnyElement {
    opens(id, t!("Más"), Edge::Trailing, 28.0, false, glyph("ellipsis", 14.0, Look::of(cx).soft), entries, cx)
}

impl Room {
    pub(super) fn header_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        opens("rail-more", t!("Más"), Edge::Trailing, 28.0, true, glyph("ellipsis", 14.0, Look::of(cx).soft), move |_, cx| {
            me.update(cx, |room, cx| room.threads_menu_entries(cx)).unwrap_or_default()
        }, cx)
    }

    /// Complete Capy-style `Threads ...` menu (`New folder`, `Mark all as read`, `View`: `Group by`/`Density`/`Order`, `Filter`: `Search`/`Filters`, `View all threads`).
    pub(crate) fn threads_menu_entries(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let me = cx.entity().downgrade();
        let marks = &self.parts.sides.marks;
        let (grouping, density, by) = (marks.grouping(), marks.density, marks.by);

        let group_item = |to: GroupBy, icon_name: &'static str| {
            does(to.name(), &me, move |room, _, _| {
                room.parts.sides.marks.set_grouping(to);
                room.parts.sides.keep();
            })
            .icon(icon_name)
            .on(grouping == to)
        };
        let density_item = |to: Density, icon_name: &'static str| {
            does(to.name(), &me, move |room, _, _| {
                room.parts.sides.marks.density = to;
                room.parts.sides.keep();
            })
            .icon(icon_name)
            .on(density == to)
        };
        let order_item = |words: &'static str, to: By, icon_name: &'static str| {
            does(words, &me, move |room, _, _| {
                room.parts.sides.marks.by = to;
                room.parts.sides.keep();
            })
            .icon(icon_name)
            .on(by == to)
        };
        let order_name = match by {
            By::Recent => t!("Recientes"),
            By::Date => t!("Por fecha"),
            By::State => t!("Por estado"),
        };

        let mut all = vec![
            does(t!("Nueva carpeta"), &me, |room, window, cx| room.start_new_folder(window, cx)).icon("folder-plus"),
            does(t!("Añadir proyecto"), &me, |_, _, cx| super::spaces::choose(None, cx)).icon("folder-open"),
            does(t!("Marcar todo como leído"), &me, |room, _, cx| room.mark_all_read(cx)).icon("checks"),
            Item::line(),
            Item::header(t!("Vista")),
            Item::more(t!("Agrupar por"), vec![
                group_item(GroupBy::None, "list"),
                group_item(GroupBy::Projects, "folder"),
                group_item(GroupBy::Folders, "folder-open"),
            ]).icon("folder").tail_as(grouping.name(), value_chevron(grouping.name())),
            Item::more(t!("Densidad"), vec![
                density_item(Density::Compact, "list"),
                density_item(Density::Detailed, "layout-list"),
            ]).icon("eye").tail_as(density.name(), value_chevron(density.name())),
            Item::more(t!("Ordenar"), vec![
                order_item(t!("Recientes"), By::Recent, "rotate-ccw-clock"),
                order_item(t!("Por fecha"), By::Date, "calendar"),
                order_item(t!("Por estado"), By::State, "circle-dot-dashed"),
            ]).icon("sliders-horizontal").tail_as(order_name, value_chevron(order_name)),
            Item::line(),
            Item::header(t!("Filtro")),
            does(t!("Buscar hilos"), &me, |room, window, cx| room.seek(true, window, cx)).icon("search"),
            Item::more(t!("Filtros"), self.filters_menu_entries(cx)).icon("list-filter"),
            Item::line(),
            does(t!("Ver todos los hilos"), &me, |room, window, cx| crate::stage::open(room, crate::stage::Page::Threads, window, cx)).icon("list"),
            does(t!("Ver archivadas"), &me, |room, window, cx| crate::stage::open(room, crate::stage::Page::Archived, window, cx)).icon("archive"),
        ];
        if !self.parts.sides.filters.is_empty() || self.parts.sides.marks.since != Since::All {
            all.push(Item::line());
            all.push(does(t!("Limpiar filtros"), &me, |room, _, _| {
                room.parts.sides.filters.clear();
                room.parts.sides.marks.since = Since::All;
                room.parts.sides.keep();
            }).icon("x"));
        }
        all
    }

    /// Reusable Capy-style `Filters` submenu (`Project`, `PR status`, `Settled`, `Since`).
    pub(crate) fn filters_menu_entries(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let me = cx.entity().downgrade();
        let filters = self.parts.sides.filters.clone();
        let since = self.parts.sides.marks.since;

        // Project submenu: All, each project with conversations/spaces, and Without project.
        let mut projects: Vec<String> = self.desk.read(|s| {
            let mut set: Vec<String> = s.prefs.spaces.clone();
            for c in s.talks() {
                if let Some(p) = &c.project {
                    if !set.contains(p) { set.push(p.clone()); }
                }
            }
            set
        });
        projects.sort_by_key(|p| list::place(Some(p)).to_lowercase());
        let mut proj_items = vec![
            does(t!("Todos los proyectos"), &me, |room, _, _| room.parts.sides.filters.project = None).on(filters.project.is_none()),
        ];
        for p in projects {
            let active = filters.project.as_ref() == Some(&Some(p.clone()));
            let name = list::place(Some(&p));
            proj_items.push(does(name, &me, move |room, _, _| room.parts.sides.filters.project = Some(Some(p.clone()))).icon("folder").on(active));
        }
        proj_items.push(does(t!("Sin proyecto"), &me, |room, _, _| room.parts.sides.filters.project = Some(None)).icon("folder-dashed").on(filters.project == Some(None)));

        // PR status submenu matching Capy (`Ready`, `Pending`, `Draft`, `Merged`, `Failed`, `Closed`, `No PR`).
        let mut pr_items = vec![
            does(t!("Todos"), &me, |room, _, _| room.parts.sides.filters.pr = None).on(filters.pr.is_none()),
            Item::line(),
        ];
        for pr in PrState::ALL {
            pr_items.push(
                does(pr.label(), &me, move |room, _, _| room.parts.sides.filters.pr = Some(pr))
                    .picture(pr_dot(pr))
                    .on(filters.pr == Some(pr)),
            );
        }

        // Settled submenu (`Show`, `Hide`, `Only settled`).
        let settled_items: Vec<Item> = SettledFilter::ALL.into_iter().map(|mode| {
            does(mode.label(), &me, move |room, _, _| room.parts.sides.filters.settled = mode)
                .on(filters.settled == mode)
        }).collect();

        let mut out = vec![
            Item::more(t!("Proyecto"), proj_items).icon("folder"),
            Item::more(t!("Estado de PR"), pr_items).icon("git-pull-request"),
            Item::more(t!("Resueltos"), settled_items).icon("circle-check"),
            Item::more(t!("Desde"), since_entries(since, &me)).icon("clock"),
        ];
        if !filters.is_empty() || since != Since::All {
            out.push(Item::line());
            out.push(does(t!("Limpiar filtros"), &me, |room, _, _| {
                room.parts.sides.filters.clear();
                room.parts.sides.marks.since = Since::All;
                room.parts.sides.keep();
            }).icon("x"));
        }
        out
    }

    pub(crate) fn crew_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        more("crew-more", move |_, _| vec![does(t!("Ver todos"), &me, |room, window, cx| room.show_agents(window, cx)).sf("person.2", "users"), does(t!("Nuevo agente…"), &me, |room, window, cx| room.create_agent(window, cx)).sf("plus", "plus"), does(t!("Nuevo grupo…"), &me, crate::crew::bands::create).sf("person.2", "users")], cx)
    }
    pub(crate) fn boards_menu(&self, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        more("boards-more", move |_, _| vec![does(t!("Abrir el último"), &me, crate::canvas::open_last).sf("clock.arrow.circlepath", "rotate-ccw-clock"), does(t!("Lienzo nuevo"), &me, |room, window, cx| room.new_canvas(window, cx)).sf("square.on.circle", "shapes")], cx)
    }
    /// Whose Bruh this is: Settings, Usage, Appearance (the mode and the theme of colour), plus quick links and auto-archive notice.
    pub(crate) fn me_menu_entries(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let me = cx.entity().downgrade();
        let owner: SharedString = crate::owner::name().into();
        let auto_count = crate::archive::auto_count(self);
        let scheme = crate::scenery::current_scheme(cx);
        let page = |words: &'static str, to: settings::Page| does(words, &me, move |room, window, cx| room.configure(Some(to), window, cx));
        // With its name already in the foot, the menu does not say it again.
        let mut all = if self.pages_at_top() { vec![] } else { vec![Item::header(owner)] };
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
        // The pages that are not in the bar, because the user took them away or because they are of its other half.
        let away = self.ways_elsewhere();
        if !away.is_empty() { all.push(Item::more(t!("Más páginas"), away.into_iter().map(|way| does(way.title(), &me, move |room, window, cx| way.turn(room, window, cx)).icon(way.icon())).collect()).icon("layout-grid")); }
        let appearance_items: Vec<Item> = crate::scenery::Scheme::ALL.into_iter().map(|to| {
            let icon_name = match to {
                crate::scenery::Scheme::System => "monitor",
                crate::scenery::Scheme::Light => "sun",
                crate::scenery::Scheme::Dark => "moon",
            };
            Item::row(to.title(), move |window, cx| crate::scenery::choose(true, window, cx, |c| c.scheme = to))
                .icon(icon_name)
                .on(scheme == to)
        }).collect();
        // One can try several with the menu open: its name changes and the menu does not.
        let (room, widest) = (me.clone(), crate::scenery::colours().chain([crate::scenery::current_backdrop(cx)]).map(|b| b.title()).max_by_key(|t| t.chars().count()).unwrap_or_default());
        let design = if crate::interface::new() { t!("Nuevo") } else { t!("Clásico") };
        all.push(Item::more(t!("Apariencia"), vec![
            Item::more(t!("Modo"), appearance_items).icon("monitor").tail_as(scheme.title(), value_chevron(scheme.title())),
            Item::panel(t!("Tema"), move |_, cx| crate::scenery::looks::themes::Themes::open(&room, cx)).picture(|_, cx| crate::scenery::looks::themes::seal(cx)).tail_as(widest, |window, cx| value_chevron(crate::scenery::current_backdrop(cx).title())(window, cx)),
            Item::more(t!("Diseño"), [(true, t!("Nuevo")), (false, t!("Clásico"))].map(|(new, words)| {
                let me = me.clone();
                Item::row(words, move |_, cx| { let _ = me.update(cx, |room, cx| crate::interface::wear(room, new, cx)); }).on(crate::interface::new() == new)
            }).to_vec()).icon("app-window").tail_as(design, value_chevron(design)),
        ]).icon("contrast"));
        let spoken = self.body.prefs.text("language");
        let tongues = [("auto", t!("Automático")), ("es", "Español"), ("en", "English"), ("zh", "简体中文")];
        let chosen = tongues.iter().find(|t| t.0 == spoken).unwrap_or(&tongues[0]).1;
        all.push(Item::more(t!("Idioma"), tongues.map(|(key, words)| {
            let me = me.clone();
            Item::row(words, move |_, cx| { let _ = me.update(cx, |room, cx| room.speak(key, cx)); }).on(words == chosen)
        }).to_vec()).icon("languages").tail_as(chosen, value_chevron(chosen)));
        all.push(Item::line());
        all.push(page(t!("Cuentas y modelos…"), settings::Page::Accounts).sf("person.crop.circle", "circle-user-round"));
        all.push(page(t!("Permisos y memoria…"), settings::Page::Trust).sf("checkmark.shield", "shield-check"));
        all.push(page(t!("Aspecto de Bruh…"), settings::Page::Avatar).sf("face.smiling", "face-slightly-smiling"));
        all
    }
    pub(super) fn me_menu(&self, face: impl IntoElement, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        let owner: SharedString = crate::owner::name().into();
        opens("me", owner, Edge::Leading, 30.0, false, face, move |_, cx| {
            me.update(cx, |room, cx| room.me_menu_entries(cx)).unwrap_or_default()
        }, cx)
    }
    /// What else can be done with a project: see its folder, or take an empty one out of the bar.
    pub(super) fn project_more(&self, path: String, cx: &mut Context<Self>) -> AnyElement {
        let me = cx.entity().downgrade();
        // Only one with nothing in it leaves the bar: the others are there for their conversations.
        let bare = self.desk.read(|s| s.prefs.spaces.contains(&path) && !s.talks().any(|c| c.project.as_ref() == Some(&path)));
        opens(format!("n{path}"), t!("Más"), Edge::Trailing, 30.0, true, glyph("ellipsis", 14.0, Look::of(cx).ink.opacity(0.82)), move |_, _| {
            let (show, gone) = (path.clone(), path.clone());
            let reveal = Item::row(if cfg!(windows) { t!("Mostrar en el Explorador") } else { t!("Mostrar en Finder") }, move |_, cx| cx.reveal_path(std::path::Path::new(&show)));
            let mut all = vec![if cfg!(target_os = "macos") { reveal.logo(crate::links::mark("Finder")) } else { reveal.sf("folder", "folder-open") }];
            if bare { all.push(does(t!("Quitar de la barra"), &me, move |room, _, _| { room.desk.drop_space(&gone); if room.new.project.as_ref() == Some(&gone) { room.new.project = None; } }).sf("minus", "minus")); }
            all
        }, cx)
    }
    /// What the right button or hover `...` offers on a conversation, at the pointer.
    pub(super) fn chat_menu(&mut self, id: &str, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let all = self.chat_entries(id, false, cx);
        menu::open(all, Bounds::new(point(at.x, at.y - px(menu::GAP)), size(px(0.0), px(0.0))), true, window, cx);
    }
    /// What can be done with a conversation (matching Capy's row menu + Bruh's workspace actions).
    pub(super) fn chat_entries(&mut self, id: &str, title: bool, cx: &mut Context<Self>) -> Vec<Item> {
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
        let settled = e.done.is_some();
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
        all.push(if e.pinned { with(t!("Desanclar"), |room, id, _, cx| room.pin(id, cx)).sf("pin.slash", "pin-off") } else { with(t!("Anclar arriba"), |room, id, _, cx| room.pin(id, cx)).sf("pin", "pin") });
        // Move to -> Projects and/or Custom Sidebar Folders.
        let mut move_items: Vec<Item> = Vec::new();
        if e.project.is_none() && e.of.is_none() && !e.alone {
            for to in self.desk.read(|s| s.prefs.projects.clone()) {
                let id = id.clone();
                move_items.push(does(list::place(Some(&to)), &me, move |room, _, cx| { let done = room.desk.enter_space(&id, &to, room.new.apart); room.say(done, cx); }).icon("folder"));
            }
            move_items.push(with(t!("Elegir carpeta…"), |_, id, _, cx| super::spaces::choose(Some(id.into()), cx)).icon("folder-open"));
            move_items.push(with(t!("Crear uno con sus archivos"), |room, id, _, cx| super::spaces::grow(room, id, cx)).icon("folder-plus"));
        } else if self.chat.as_ref() != Some(&id) {
            let places: Vec<Option<String>> = std::iter::once(None).chain(self.desk.read(|s| s.prefs.projects.clone()).into_iter().map(Some)).filter(|p| *p != e.project).collect();
            for to in places {
                let id = id.clone();
                move_items.push(does(list::place(to.as_deref()), &me, move |room, _, _| room.carry(&id, None, to.as_deref())).icon("folder"));
            }
        }
        let folders = self.parts.sides.marks.folders.clone();
        if !folders.is_empty() || e.folder.is_some() {
            if !move_items.is_empty() { move_items.push(Item::line()); }
            move_items.push(Item::header(t!("Carpetas")));
            for f in folders {
                let (cid, fid, active) = (id.clone(), f.id.clone(), e.folder.as_deref() == Some(f.id.as_str()));
                move_items.push(does(f.name, &me, move |room, _, _| {
                    room.parts.sides.marks.set_folder(&cid, Some(&fid));
                    room.parts.sides.keep();
                }).icon("folder").on(active));
            }
            if e.folder.is_some() {
                let cid = id.clone();
                move_items.push(does(t!("Quitar de carpeta"), &me, move |room, _, _| {
                    room.parts.sides.marks.set_folder(&cid, None);
                    room.parts.sides.keep();
                }).icon("x"));
            }
        }
        if !move_items.is_empty() {
            all.push(Item::more(t!("Mover a"), move_items).icon("folder").enabled(!working));
        }
        all.push((if title { with(t!("Cambiar nombre"), |room, id, window, cx| { room.rename_start(id, window, cx); room.parts.sides.heading = true; }) } else { with(t!("Cambiar nombre"), |room, id, window, cx| room.rename_start(id, window, cx)) }).sf("pencil", "pencil"));
        {
            let link = format!("bruh://thread/{id}");
            all.push(Item::row(t!("Copiar enlace"), move |_, cx| crate::shortcuts::copy(link.clone(), cx)).icon("link"));
        }
        // Fork from the last assistant message (works from both row menu and title menu).
        if let Some(item) = self.desk.read(|s| s.chat(&id).and_then(|c| c.items.iter().rev().find(|i| !i.mine && i.client.is_some()).map(|i| i.id.clone()))) {
            let cid = id.clone();
            all.push(does(t!("Bifurcar"), &me, move |room, window, cx| room.fork_from(&cid, &item, window, cx)).sf("arrow.triangle.branch", "git-fork").enabled(!working));
        }
        // Automate this thread: opens Automations form pre-seeded with this thread's title, project & first prompt.
        {
            let (name, project, prompt) = self.desk.read(|s| {
                s.chat(&id).map(|c| {
                    let first = c.items.iter().find(|i| i.mine).map(|i| i.text.clone()).unwrap_or_default();
                    (c.title.clone(), c.project.clone().unwrap_or_default(), first)
                }).unwrap_or_default()
            });
            all.push(does(t!("Automatizar este hilo"), &me, move |room, window, cx| {
                let mut r = bruh_core::routine::Routine::default();
                r.name = name.clone();
                r.project = project.clone();
                r.prompt = prompt.clone();
                crate::room::settings::automations::page::visit(room, window, cx);
                room.open_form(Some(r), window, cx);
            }).icon("calendar-clock"));
        }
        if e.project.is_none() && e.of.is_none() && !e.alone {
            let shelf = self.desk.shelf(&id);
            if shelf.read_dir().is_ok_and(|mut all| all.next().is_some()) { all.push(does(t!("Ver sus archivos"), &me, move |_, _, cx| cx.reveal_path(&shelf)).sf("folder", "folder-open")); }
        }
        if title {
            let ready = !self.live();
            all.push(Item::line());
            all.push(Item::more(t!("Modo de permisos"), {
                let now = chat_access(self);
                crate::typing::additions::levels(&me, if now.looks() { self.level() } else { now }, now == Access::Plan)
            }).sf("checkmark.shield", "shield-check"));
            all.push(with(t!("Resumir la conversación"), |room, id, _, cx| { let done = room.desk.compact(id); room.say(done, cx); }).sf("rectangle.compress.vertical", "fold-vertical").enabled(ready));
        }
        all.push(Item::line());
        let is_unread = self.desk.read(|s| s.chat(&id).is_some_and(|c| c.news)) || self.parts.sides.unread.as_deref() == Some(id.as_str());
        if is_unread {
            all.push(with(t!("Marcar como leída"), |room, id, _, _| {
                if room.parts.sides.unread.as_deref() == Some(id) { room.parts.sides.unread = None; }
                room.desk.seen(id);
            }).icon("checks").letter("U"));
        } else if matches!(e.status, Status::Idle | Status::Ready) {
            all.push(with(t!("Marcar como no leída"), |room, id, _, _| {
                if room.chat.as_deref() == Some(id) { room.parts.sides.unread = Some(id.into()); }
                room.desk.edit(id, |c| c.news = true);
            }).sf("message.badge", "message-circle-more").letter("U"));
        }
        if !working {
            if settled {
                all.push(with(t!("Reabrir hilo"), |room, id, _, cx| room.settle(id, false, cx)).icon("rotate-ccw").letter("S"));
            } else {
                all.push(with(t!("Marcar como resuelto"), |room, id, _, cx| room.settle(id, true, cx)).icon("circle-check").letter("S"));
            }
            all.push(with(t!("Archivar"), |room, id, window, cx| { room.archive_chat(id, false, window, cx); }).sf("archivebox", "archive").letter("A"));
            if title {
                // Here the question is its own menu: the bar, where it is asked otherwise, may be closed.
                all.push(Item::more(t!("Borrar"), vec![Item::header(t!("No se puede deshacer")), with(t!("Borrar conversación"), |room, id, window, cx| room.start_erase(id, window, cx)).sf("trash", "trash").danger(true)]).sf("trash", "trash").danger(true));
            } else {
                all.push(with(t!("Borrar…"), |room, id, _, _| room.parts.sides.erasing = Some(id.into())).sf("trash", "trash").danger(true).letter("D"));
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
        }, face).rounded(crate::look::corner::BUTTON).cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.07))).active(|s| s.opacity(0.82));
        tip("tip title-more", t!("Más")).edge(Edge::Center).child(button).into_any_element()
    }
}
/// What the open conversation may do now, as the button by its field says.
fn chat_access(room: &Room) -> Access { room.of(|c| c.access).unwrap_or(room.new.access) }
