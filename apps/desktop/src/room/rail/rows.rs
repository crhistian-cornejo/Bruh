//! The rows of the bar, as `RailLines.swift`: a conversation and what it is doing, the name of a project or of a part, the line
//! that shows more, the question before erasing and what an erased one leaves behind.
use crate::speech::tip::Named as _;
use bruh_ui::components::{Cut, Key, Question, key, unseen};
use super::{*, drag::{Carried, Shelf, carried, mark_line}};
use crate::{feel::{RowLight, row, tint}, sides::{action, geometry::{EDGE, ICON, OUT, PAIR, PART, ROW}, Gone, ASK_CARD, dust, list::{ago, initials, place, tone}, logo}};

/// A conversation with a second line, without its edge.
const LISTED: f32 = 50.0;
/// The colours of the tiles of the projects with no logo, from their top left corner to the opposite one. The user asked for
/// colour here; none of them is the blue of the accent.
const TILES: [(u32, u32); 9] = [(0xf0795a, 0xc4453b), (0xe8a13a, 0xb96b16), (0x55b46e, 0x24804b), (0x2faea4, 0x137774), (0xe06c93, 0xb13a6b), (0xa574c4, 0x6f4394), (0x9aa648, 0x66752a), (0xb98a6a, 0x855a40), (0x7c8798, 0x4e586b)];

/// The tile of a project raised like a key, lit from above: a hair of shadow under it, light on its top edge and shade along the bottom.
fn raised(tile: Div) -> Div {
    let radius = f32::from(corner::CHIP);
    tile.relative().shadow(vec![shadow(0.2, 1.5, 0.75)])
        .child(crate::finish::lip(radius, 0.0, gpui::white().opacity(0.34))).child(crate::finish::foot(radius, gpui::black().opacity(0.16)))
}

pub(super) fn green(l: &Look, cx: &App) -> Hsla { if crate::scenery::on_place(cx) { l.good } else { rgb(if l.paper.l < 0.5 { 0x30d158 } else { 0x34c759 }).into() } }
pub(super) fn orange(l: &Look, cx: &App) -> Hsla { if crate::scenery::on_place(cx) { l.wait } else { rgb(if l.paper.l < 0.5 { 0xff9f0a } else { 0xff9500 }).into() } }

/// The mark of one that waits for another, with the name of the other under the pointer.
pub(super) fn waits(id: &str, name: &str, l: &Look) -> AnyElement {
    crate::speech::tip::tip(format!("tip waits {id}"), tf!("Espera a «{name}»", name = name)).child(glyph("clock", 14.0, l.soft)).into_any_element()
}

impl Room {
    /// The row of a conversation. It is only made when it can be seen: with hundreds of them, each step of the pointer over the
    /// bar made them all again. The ones that are taller than the rest for a moment are always made, for the list to know it.
    pub(super) fn chat_row(&mut self, e: &Entry, listed: bool, light: &Entity<RowLight>, cx: &mut Context<Self>) -> AnyElement {
        let s = &self.parts.sides;
        let is = |who: &Option<String>| who.as_deref() == Some(e.id.as_str());
        let fresh = crate::interface::new();
        let own = s.gone.iter().any(|g| g.entry.id == e.id) || is(&s.erasing) || is(&s.renaming) || is(&self.risky) || !fresh;
        if own { return self.whole_row(e, listed, light, cx); }
        let tall = if listed { LISTED } else { ROW } + 2.0 + 1.0;
        let (me, e, light) = (cx.entity().downgrade(), e.clone(), light.clone());
        unseen(tall, move |_, cx| me.update(cx, |room, cx| room.whole_row(&e, listed, &light, cx)).unwrap_or_else(|_| div().into_any_element())).into_any_element()
    }
    fn whole_row(&mut self, e: &Entry, listed: bool, light: &Entity<RowLight>, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let s = &self.parts.sides;
        if let Some(g) = s.gone.iter().find(|g| g.entry.id == e.id).cloned() { return self.leaving(g, true, cx); }
        let id = e.id.clone();
        if s.erasing.as_deref() == Some(&id) {
            let card = self.confirm_card(&id, true, true, cx);
            return div().pb(px(1.0)).child(fade_in(SharedString::from(format!("q{id}")), card, cx)).into_any_element();
        }
        if s.renaming.as_deref() == Some(&id) && !s.heading {
            let Some(field) = s.rename.clone() else { return div().into_any_element() };
            return TextField::new(&field, cx).h(px(if listed { PAIR } else { ROW })).mb(px(1.0)).px(px(EDGE)).font_weight(FontWeight::MEDIUM)
                .on_escape(cx.listener(|room, _, _, cx| { room.parts.sides.renaming = None; cx.notify(); })).into_any_element();
        }
        // Only while it is what is seen: with the inbox or another page open, that one is the place.
        let current = self.parts.stage.page == crate::stage::Page::Chat && self.chat.as_ref() == Some(&id);
        // The other half of a divided chat is painted too, fainter: both are on screen and one has the keyboard.
        let beside = self.parts.stage.page == crate::stage::Page::Chat && self.beside(&id);
        let hot = s.hot.as_deref() == Some(&id);
        let grouped = s.marks.grouping() == GroupBy::Projects && !s.searching;
        let working = e.status == Status::Working;
        let alert = list::needs_attention(&e.status);
        let dark = l.paper.l < 0.5;
        let name = div().flex_1().min_w_0().truncate().text_size(text::BODY).when(current || alert, |d| d.font_weight(FontWeight::MEDIUM))
            .text_color(if current || beside || hot || working || alert { l.ink } else if e.done.is_some() { crate::scenery::quiet_ink(&l, cx) } else { l.ink.opacity(0.84) }).child(crate::decode::name(&id, e.title.clone()));
        let mark: AnyElement = match e.status {
            // At rest, but not done.
            Status::Idle | Status::Ready if e.awaits.is_some() => waits(&id, e.awaits.as_deref().unwrap_or_default(), &l),
            Status::Idle if self.desk.canvas_of(&id).is_some_and(|k| k.on) => glyph("square.on.circle", 14.0, l.faint).bold(false).into_any_element(),
            Status::Idle => div().text_size(text::SMALL).text_color(l.faint).whitespace_nowrap().child(ago(e.updated, now())).into_any_element(),
            Status::Waiting => div().size(px(17.0)).flex_none().rounded_full().bg(l.ink).flex().items_center().justify_center().child(glyph("hand", 12.0, l.paper)).into_any_element(),
            Status::Ready => glyph("check", 14.0, green(&l, cx)).into_any_element(),
            Status::Working => {
                let shape = self.desk.read(|s| crate::speech::matrix::Shape::from_chat(s, &id));
                state_mark_shape(&id, &e.status, shape, cx)
            }
            _ => state_mark(&id, &e.status, cx),
        };
        // The done ones rest whole: their time and their second line stay calm unless selected or hovered.
        let rest = if e.done.is_some() && !current && !hot && !crate::scenery::on_place(cx) { 0.72 } else { 1.0 };
        // Under the pointer, Capy's clean Archive + `...` controls take the right slot without shifting text.
        let trailing = div().min_w(px(if hot { if working { 26.0 } else { 46.0 } } else { 16.0 })).flex().justify_end().items_center().opacity(if hot { 0.0 } else { rest })
            .map(|d| if hot { d.child(crate::pane::spark::inside(mark)) } else { d.child(mark) });
        let signs = div().flex().items_center().gap(px(4.0))
            .when(e.alone, |d| d.child(sign(SharedString::from(format!("auto{id}")), "calendar-clock", t!("Ver las automatizaciones"), cx)
                .on_click(cx.listener(|room, _, window, cx| { cx.stop_propagation(); crate::stage::open(room, Page::Automations, window, cx); }))))
            .when(e.pr != list::PrState::None, |d| { let of = id.clone(); d.child(sign(SharedString::from(format!("pr{id}")), if e.pr == list::PrState::Merged { "git-merge" } else { "git-pull-request" }, tf!("Pull request: {state}", state = e.pr.label()), cx)
                .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); room.show(Some(of.clone()), window, cx); crate::review::open(room, None, None, cx); }))) })
            // Its pull request already says that it has a branch of its own.
            .when(e.apart && e.pr == list::PrState::None, |d| { let of = id.clone(); d.child(sign(SharedString::from(format!("copy{id}")), "git-branch", t!("Trabaja en su propia copia. Ver los cambios"), cx)
                .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); room.show(Some(of.clone()), window, cx); crate::review::open(room, None, None, cx); }))) });
        let fold = crate::crew::team::counter(self, &id, cx);
        // Under the name of its project it is not said again.
        let fresh = crate::interface::new();
        let headed = fresh && grouped && e.project.is_some() && !e.pinned && e.done.is_none();
        let inside = if listed {
            let project = e.project.clone();
            // What Antigravity lends from Anthropic is Claude, with its mark, as the chat says it.
            let lent = e.client.is_some_and(|c| bruh_core::catalog::lent(c, &e.model));
            let logo_of = e.client.map(|c| crate::speech::brand::maker(Some(c), &e.model, 12.5));
            let (chip, under, end) = match (&project, e.client) {
                (None, Some(client)) => (div().size(px(15.0)).flex_none().flex().items_center().justify_center().children(logo_of).into_any_element(), if lent { "Claude".to_owned() } else { client.name().to_owned() }, None),
                _ => (self.chip_of(project.as_deref(), cx), place(project.as_deref()), logo_of),
            };
            let under = e.awaits.as_ref().map_or(under, |name| tf!("Espera a «{name}»", name = name));
            let branch = e.branch.as_deref().map(|b| b.rsplit('/').next().unwrap_or(b).to_owned());
            let says = |words: String, ink: Hsla| div().min_w_0().truncate().text_size(text::SMALL).text_color(ink).child(words);
            let dot = || div().flex_none().text_size(text::SMALL).text_color(l.faint).child("·");
            div().h(px(LISTED)).flex().flex_col().justify_center().gap(px(4.0))
                .child(div().h(px(17.0)).flex().items_center().gap(px(6.0)).child(name).child(trailing))
                .child(
                    div().h(px(16.0)).flex().items_center().gap(px(5.0)).opacity(rest)
                        .when(e.pinned, |d| d.child(glyph("pin", 11.5, l.faint)))
                        .when(fresh && e.under, |d| d.child(glyph("corner-down-right", 12.0, l.faint)))
                        .child(chip)
                        .map(|d| if headed && e.awaits.is_none() {
                            let who = e.client.map(|c| if lent { "Claude" } else { c.name() }).unwrap_or_default().to_owned();
                            d.child(dot()).children(end).child(says(branch.unwrap_or(who), l.soft).flex_1())
                        } else {
                            d.child(says(under, l.soft)).when(end.is_some() || branch.is_some(), |d| d.child(dot())).children(end)
                                .map(|d| match branch { Some(b) => d.child(says(b, l.faint).flex_1()), None => d.child(div().flex_1()) })
                        })
                        .child(signs)
                        .children(fold),
                )
        } else {
            div().child(
                div().h(px(ROW)).flex().items_center().gap(px(6.0))
                    .child(name)
                    .when(e.pinned, |d| d.child(glyph("pin", 11.5, l.faint)))
                    .child(signs)
                    .children(fold)
                    .child(trailing),
            )
        };
        // Under its conversation it steps in, with the mark of where it hangs from.
        let inside = if e.under && !(fresh && listed) { div().flex().items_center().gap(px(7.0)).child(glyph("corner-down-right", 12.0, l.faint)).child(inside.flex_1().min_w_0()) } else { inside };
        let (show, over, ask, pinned) = (id.clone(), id.clone(), self.risky.as_ref() == Some(&id), e.pinned);
        let (menu_of, aim, dropped, held) = (id.clone(), id.clone(), e.clone(), carried(&id, &e.title));
        let passing = crate::scenery::passing(self, &id, if listed { "listed" } else { "rail" }, 9.0, cx);
        let (selected_bg, selected_border) = crate::scenery::picked(cx);
        let line = row(light, SharedString::from(format!("r{id}"))).rounded(corner::ROW).cursor_pointer()
            // The new one always has its edge, seen or not: being chosen moves no letter. The light that goes over it has the same corners.
            .map(|d| if fresh { d.px(px(EDGE - 1.0)).border_1().border_color(gpui::transparent_black()) } else { d.px(px(if listed { 10.0 } else { EDGE })) })
            .when(current, |d| {
                d.bg(selected_bg)
                    .border_1()
                    .border_color(selected_border)
                    .when(!dark && crate::interface::new(), |d| d.shadow(vec![shadow(0.05, 4.0, 1.0)]))
            })
            .when(beside && !current, |d| d.bg(l.ink.opacity(0.045)))
            .active(|s| s.bg(l.ink.opacity(0.10)))
            .children(passing).children((self.tied() && (current || beside)).then(|| crate::room::bond::tie(self.ends(), beside as usize))).child(inside)
            .on_click(cx.listener(move |room, _, window, cx| room.show(Some(show.clone()), window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |room, ev: &MouseDownEvent, window, cx| { cx.stop_propagation(); room.chat_menu(&menu_of, ev.position, window, cx); }))
            .on_drag(held, |held, _, _, cx| cx.new(|_| held.clone()))
            .when(!listed || pinned, |d| d.on_drag_move::<Carried>(cx.listener(move |room, ev: &DragMoveEvent<Carried>, _, cx| room.aim(&aim, ev, cx))))
            .on_drop(cx.listener(move |room, held: &Carried, _, cx| room.drop_on(&held.id, &dropped, listed, cx)));
        let aimed = (!listed || pinned) && self.aimed(&id, cx);
        let buttons = hot.then(|| {
            let (arch, more_id) = (id.clone(), id.clone());
            let me = cx.entity().downgrade();
            let more_trigger = crate::typing::menu::trigger(
                SharedString::from(format!("row-more-{id}")),
                true,
                move |_, cx| me.update(cx, |room, cx| room.chat_entries(&more_id, false, cx)).unwrap_or_default(),
                div().size(px(22.0)).flex().items_center().justify_center().rounded(px(6.0)).cursor_pointer()
                    .hover(move |s| s.bg(l.ink.opacity(0.12)))
                    .child(glyph("ellipsis", 14.0, l.soft)),
            );
            let what = div().absolute().right(px(5.0)).top(px(if listed { 5.0 } else { 4.0 })).flex().items_center().gap(px(1.0))
                .when(!working, |d| {
                    d.child(tool(SharedString::from(format!("arch{id}")), "archive", t!("Archivar conversación"), cx)
                        .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); room.archive_chat(&arch, false, window, cx); })))
                })
                .child(more_trigger);
            if cx.reduce_motion() { what.into_any_element() } else { what.with_animation(SharedString::from(format!("in{id}")), Animation::new(std::time::Duration::from_millis(120)).with_easing(ease_out), |d, t| d.opacity(t)).into_any_element() }
        });
        let whole = div().id(SharedString::from(format!("w{id}"))).relative().flex().flex_col().pb(px(1.0))
            .on_hover(cx.listener(move |room, on: &bool, _, cx| {
                let s = &mut room.parts.sides;
                if *on { s.hot = Some(over.clone()); } else if s.hot.as_deref() == Some(over.as_str()) { s.hot = None; }
                peek::over(room, &over, *on, cx);
                cx.notify();
            }))
            .when(fresh && hot, |d| d.child(peek::spot(self)).capture_any_mouse_down(cx.listener(|room, _, _, cx| peek::hush(room, cx))))
            .child(line).children(buttons).when(aimed, |d| d.child(mark_line(l.ink)))
            .when(ask, |d| d.child(self.still_has_changes(&id, cx)))
            .into_any_element();
        whole
    }
    /// The question before erasing, in the narrow bar or in the page. Its width is measured, to draw it again for its dust.
    pub(super) fn confirm_card(&mut self, id: &str, slim: bool, interactive: bool, cx: &mut Context<Self>) -> Div {
        let l = Look::of(cx);
        let width = if slim { self.parts.sides.slim_width.clone() } else { self.parts.sides.page_width.clone() };
        let named = |key: &str| SharedString::from(format!("{key}-{id}"));
        let keep = key(named("keep"), t!("Cancelar"), Key::Keep, Cut::SMALL, cx).when(interactive, |d| d.on_click(cx.listener(|room, _, _, cx| { (room.parts.sides.erasing, room.parts.sides.asking) = (None, None); cx.notify(); })));
        let erase = id.to_owned();
        let yes = key(named("erase"), t!("Borrar"), Key::Loses, Cut::SMALL, cx).when(interactive, |d| d.on_click(cx.listener(move |room, _, window, cx| room.start_erase(&erase, window, cx))));
        div().relative().h(px(ASK_CARD))
            .when(interactive, |d| d.child(canvas(move |b, window, _| { let w = f32::from(b.size.width); if (width.get() - w).abs() > 0.5 { width.set(w); window.request_animation_frame(); } }, |_, _, _, _| {}).absolute().inset_0()))
            .child(Question::new("trash", bruh_lang::tr(if slim { dust::ASK_SLIM } else { dust::ASK })).small().ink(l.bad).key(keep).key(yes))
    }
    /// Under a conversation whose copy has work that is nowhere else: it is not lost in one click.
    pub(super) fn still_has_changes(&mut self, id: &str, cx: &mut Context<Self>) -> Div {
        let id = id.to_owned();
        let arch = self.risky_archive;
        let label = if arch { t!("Archivar también los cambios") } else { t!("Borrar también los cambios") };
        div().px(px(7.0)).py(px(6.0)).flex().flex_col().gap(px(6.0)).child(note(t!("Su copia tiene cambios que no están en ningún otro sitio."), cx))
            .child(button("erase", label, false, cx).on_click(cx.listener(move |room, _, window, cx| {
                if arch {
                    room.archive_chat(&id, true, window, cx);
                } else if room.erase(&id, true, window, cx) {
                    room.parts.sides.marks.forget(&id);
                    room.parts.sides.keep();
                }
            })))
    }
    /// An erased conversation on its way out and the room it leaves closing: as dust where it was asked about, and only fading
    /// where it was not, or with less motion.
    pub(super) fn leaving(&mut self, g: Gone, slim: bool, cx: &mut Context<Self>) -> AnyElement {
        let still = cx.reduce_motion();
        let progress = g.progress(still);
        match &g.dust {
            Some(d) if !still && g.page != slim => dust::slot(&self.parts.sides.ash, d.clone(), progress, g.tall),
            _ => {
                let t = if g.page != slim { progress * progress * (3.0 - 2.0 * progress) } else { dust::collapse(progress) };
                let card = self.confirm_card(&g.entry.id, slim, false, cx);
                div().h(px(g.tall * (1.0 - t))).overflow_hidden().opacity(1.0 - t).child(card).into_any_element()
            }
        }
    }
    /// The picture the project has of itself. The first time it is looked for, away from the window.
    fn logo(&mut self, project: &str, cx: &mut Context<Self>) -> Option<std::sync::Arc<RenderImage>> {
        if !self.parts.sides.logos.contains_key(project) {
            self.parts.sides.logos.insert(project.into(), None);
            let (of, key) = (std::path::PathBuf::from(project), project.to_owned());
            cx.spawn(async move |this, cx| {
                let Some(file) = cx.background_executor().spawn(async move { logo::find(&of) }).await else { return };
                let Ok(read) = this.update(cx, |_, cx| { let whole = ImageAssetLoader::load(Resource::Path(file.into()), cx); cx.background_spawn(async move { logo::tile(&*whole.await.ok()?) }) }) else { return };
                let found = read.await;
                if found.is_some() { let _ = this.update(cx, |room, cx| { room.parts.sides.logos.insert(key, found); cx.notify(); }); }
            }).detach();
        }
        self.parts.sides.logos.get(project).cloned().flatten()
    }
    /// The logo of a project in a small square, or its initials on a colour of its own when it has none.
    pub(crate) fn chip_of(&mut self, project: Option<&str>, cx: &mut Context<Self>) -> AnyElement { self.chip_sized(project, 15.0, cx) }
    fn chip_sized(&mut self, project: Option<&str>, side: f32, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let tile = div().size(px(side)).flex_none().flex().items_center().justify_center().rounded(corner::CHIP);
        // Its own picture made to the measure of the tile, ground and all, and raised like the others.
        if let Some(face) = project.and_then(|p| self.logo(p, cx)) { return raised(tile.child(img(ImageSource::Render(face)).size_full().rounded(corner::CHIP))).into_any_element(); }
        // With no project it is not one more of them: it stays in the ink of the text.
        let Some(p) = project else { return tile.bg(l.ink.opacity(0.09)).child(glyph("folder-dashed", 12.0, l.soft)).into_any_element() };
        let name = place(Some(p));
        let (from, to) = TILES[tone(&name, TILES.len())];
        raised(tile.bg(linear_gradient(165.0, linear_color_stop(rgb(from), 0.0), linear_color_stop(rgb(to), 1.0)))
            .text_size(px(side * 0.6)).font_weight(FontWeight::BOLD).text_color(gpui::white()).child(initials(&name))).into_any_element()
    }
    pub(super) fn project_line(&mut self, project: Option<String>, folded: bool, count: usize, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let key = project.clone().unwrap_or_default();
        let name = place(project.as_deref());
        let spot = format!("p:{key}");
        let hot = self.parts.sides.hot.as_deref() == Some(&spot);
        let turn = key.clone();
        // In the new one the name is that of a part of the list, as the rest of them; in the classic one it goes after its mark, one
        // raised piece as wide as the column of the icons, so that its relief is seen, over the line its threads hang from.
        let fresh = crate::interface::new();
        let mark = (!fresh).then(|| div().w(px(ICON)).flex().flex_none().justify_center().child(self.chip_sized(project.as_deref(), ICON, cx)));
        let toggle = crate::feel::stir(SharedString::from(format!("f{key}")), div().id(SharedString::from(format!("f{key}"))).flex_1().min_w_0().h_full().flex().items_center().gap(px(EDGE)).cursor_pointer()
            .when(fresh, |d| d.gap(px(5.0)).text_color(l.soft)).children(mark)
            .child(div().min_w_0().truncate().text_size(if fresh { text::NOTE } else { text::BODY }).font_weight(FontWeight::MEDIUM).child(name.clone()))
            .when(fresh && folded && count > 0, |d| d.child(div().flex_none().text_size(text::SMALL).text_color(l.faint).child(count.to_string())))
            .child(div().opacity(if count > 0 && (hot || folded) { 1.0 } else { 0.0 }).child(Chevron::new(format!("c{key}"), !folded).size(8.0).ink(l.faint)))
            .child(div().flex_1())
            .when(!fresh && folded && !hot && count > 0, |d| d.child(div().flex_none().text_size(text::NOTE).text_color(l.soft).child(count.to_string())))
            // One with nothing in it has nothing to fold: it starts its first conversation.
            .on_click(cx.listener(move |room, _, window, cx| { if count == 0 { return room.begin_in(Some(turn.clone()), window, cx); } room.parts.sides.marks.flip(&turn); room.parts.sides.keep(); cx.notify(); })));
        // A new thread stays in the same 30px right column and 18px glyph size as the section headers; canvas and menu sit beside it on hover.
        let starts = |id: &str, icon, says: String, cx: &App| action(SharedString::from(format!("{id}{key}")), icon, says, false, cx);
        let (begin, board) = (project.clone(), project.clone());
        let thread = starts("new-thread-", "square-pen", if project.is_none() { t!("Chat nuevo").to_owned() } else { tf!("Hilo nuevo en {name}", name = name) }, cx)
            .on_click(cx.listener(move |room, _, window, cx| room.begin_in(begin.clone(), window, cx)));
        let canvas = hot.then(|| starts("new-canvas-", "shapes", if project.is_none() { t!("Lienzo nuevo").to_owned() } else { tf!("Lienzo nuevo en {name}", name = name) }, cx)
            .on_click(cx.listener(move |room, _, window, cx| crate::canvas::start_one(room, board.clone(), window, cx))));
        let rest = project.clone().filter(|_| hot).map(|p| self.project_more(p, cx));
        let (aim, at, aimed) = (spot.clone(), project.clone(), self.aimed(&spot, cx));
        let over = spot.clone();
        let shelf = Shelf { key: key.clone(), name: name.clone().into() };
        div().id(SharedString::from(spot)).relative().map(|d| if fresh { d.h(px(PART)) } else { d.h(px(ROW)).mt(px(6.0)) }).mr(px(-OUT)).pl(px(EDGE)).flex_none().flex().items_center()
            .on_hover(cx.listener(move |room, on: &bool, _, cx| {
                let s = &mut room.parts.sides;
                if *on { s.hot = Some(over.clone()); } else if s.hot.as_deref() == Some(over.as_str()) { s.hot = None; }
                cx.notify();
            }))
            .on_drag_move::<Carried>(cx.listener(move |room, ev: &DragMoveEvent<Carried>, _, cx| room.aim(&aim, ev, cx)))
            .on_drop(cx.listener(move |room, held: &Carried, _, cx| room.drop_on_project(&held.id, at.as_deref(), cx)))
            .when(aimed, |d| d.child(div().absolute().top_0().bottom_0().left_0().right_0().rounded(corner::ROW).bg(l.ink.opacity(0.07))))
            .on_drag(shelf, |shelf, _, _, cx| cx.new(|_| shelf.clone()))
            // The buttons go beside the fold toggle, not over it, so a click on one never folds the project. They must not occlude: the
            // row would stop being under the pointer, they would go, come back with the next move and lose the click.
            .child(toggle)
            .child(div().flex_none().flex().items_center().children(rest).children(canvas).when(!fresh || hot, |d| d.child(thread)))
            .into_any_element()
    }
    /// Collapsible custom sidebar folder header with drag-and-drop assignment and hover menu.
    pub(super) fn folder_line(&mut self, folder_id: &str, name: &str, folded: bool, count: usize, cx: &mut Context<Self>) -> AnyElement {
        if self.parts.sides.renaming_folder.as_deref() == Some(folder_id) {
            if let Some(field) = self.parts.sides.folder_input.clone() {
                return TextField::new(&field, cx).h(px(ROW)).my(px(2.0)).px(px(EDGE)).font_weight(FontWeight::MEDIUM)
                    .on_escape(cx.listener(|room, _, _, cx| { room.parts.sides.renaming_folder = None; cx.notify(); }))
                    .into_any_element();
            }
        }
        let l = Look::of(cx);
        let fold_key = format!("folder:{folder_id}");
        let spot = format!("fl:{folder_id}");
        let hot = self.parts.sides.hot.as_deref() == Some(&spot);
        let aimed = self.aimed(&spot, cx);
        let fid_click = fold_key.clone();
        let fid_drop = folder_id.to_owned();
        let fid_menu = folder_id.to_owned();
        let aim = spot.clone();
        let over = spot.clone();
        let me = cx.entity().downgrade();
        let more_btn = hot.then(|| {
            let fid_r = fid_menu.clone();
            let fid_d = fid_menu.clone();
            let me_r = me.clone();
            let me_d = me.clone();
            crate::typing::menu::trigger(
                SharedString::from(format!("fl-more-{folder_id}")),
                true,
                move |_, _| {
                    let (fr, fd, mr, md) = (fid_r.clone(), fid_d.clone(), me_r.clone(), me_d.clone());
                    vec![
                        crate::typing::menu::Entry::row(t!("Cambiar nombre"), move |window, cx| {
                            let _ = mr.update(cx, |room, cx| room.rename_folder_start(&fr, window, cx));
                        }).sf("pencil", "pencil"),
                        crate::typing::menu::Entry::row(t!("Eliminar carpeta"), move |_, cx| {
                            let _ = md.update(cx, |room, cx| {
                                room.parts.sides.marks.delete_folder(&fd);
                                room.parts.sides.keep();
                                cx.notify();
                            });
                        }).sf("trash", "trash").danger(true),
                    ]
                },
                div().size(px(26.0)).flex().items_center().justify_center().rounded(px(6.0)).cursor_pointer()
                    .hover(move |s| s.bg(l.ink.opacity(0.08)))
                    .child(glyph("ellipsis", 14.0, l.soft)),
            )
        });
        div().id(SharedString::from(spot)).relative().h(px(ROW)).mt(px(4.0)).mr(px(-OUT)).pl(px(EDGE)).pr(px(4.0)).flex_none().flex().items_center().gap(px(6.0))
            .rounded(corner::ROW).when(aimed, |d| d.bg(l.ink.opacity(0.08)))
            .on_hover(cx.listener(move |room, on: &bool, _, cx| {
                let s = &mut room.parts.sides;
                if *on { s.hot = Some(over.clone()); } else if s.hot.as_deref() == Some(over.as_str()) { s.hot = None; }
                cx.notify();
            }))
            .on_drag_move::<Carried>(cx.listener(move |room, ev: &DragMoveEvent<Carried>, _, cx| room.aim(&aim, ev, cx)))
            .on_drop(cx.listener(move |room, held: &Carried, _, cx| {
                room.parts.sides.target = None;
                room.parts.sides.marks.set_folder(&held.id, Some(&fid_drop));
                room.parts.sides.keep();
                cx.notify();
            }))
            .child(
                div().id(SharedString::from(format!("fl-tog-{folder_id}"))).flex_1().min_w_0().h_full().flex().items_center().gap(px(7.0)).cursor_pointer()
                    .child(glyph(if folded { "folder" } else { "folder-open" }, 14.0, l.soft))
                    .child(div().min_w_0().truncate().text_size(text::BODY).font_weight(FontWeight::MEDIUM).text_color(l.ink.opacity(0.86)).child(name.to_owned()))
                    .when(count > 0, |d| d.child(div().text_size(text::SMALL).text_color(l.faint).child(count.to_string())))
                    .child(div().opacity(if folded || hot { 1.0 } else { 0.45 }).child(Chevron::new(format!("fc{folder_id}"), !folded).size(8.0).ink(l.faint)))
                    .on_click(cx.listener(move |room, _, _, cx| {
                        room.parts.sides.marks.flip(&fid_click);
                        room.parts.sides.keep();
                        cx.notify();
                    })),
            )
            .children(more_btn)
            .into_any_element()
    }
    /// The name of a part of the list, with how many it has. With something to fold, a click folds it.
    pub(super) fn section(&mut self, key: &'static str, words: &'static str, count: usize, folded: Option<bool>, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let accepts = matches!(key, "pins" | "active");
        let aimed = accepts && self.aimed(key, cx);
        // As the name of a project: how many when it is folded, and the arrow under the pointer.
        let (shut, group) = (folded != Some(false), SharedString::from(format!("part {key}")));
        div().id(key).group(group.clone()).h(px(PART)).flex_none().flex().items_center().gap(px(5.0)).px(px(EDGE)).rounded(corner::ROW).text_color(l.soft).when(aimed, |d| d.bg(l.ink.opacity(0.07)))
            .when(accepts, |d| d.on_drag_move::<Carried>(cx.listener(move |room, ev: &DragMoveEvent<Carried>, _, cx| room.aim(key, ev, cx)))
                .on_drop(cx.listener(move |room, held: &Carried, _, cx| room.drop_on_part(&held.id, key, cx))))
            .child(div().text_size(text::NOTE).font_weight(FontWeight::MEDIUM).child(words))
            .when(count > 0 && (shut || key == "done"), |d| d.child(div().text_size(text::SMALL).text_color(l.faint).child(count.to_string())))
            .when_some(folded, |d, shut| d.cursor_pointer().child(div().when(!shut, |d| d.opacity(0.0).group_hover(group, |s| s.opacity(1.0))).child(Chevron::new(format!("s{key}"), !shut).size(8.0).ink(l.faint))).on_click(cx.listener(move |room, _, _, cx| {
                let m = &mut room.parts.sides.marks;
                match key { "pins" => m.pins_folded = !m.pins_folded, "done" => m.done_folded = !m.done_folded, part => m.flip(part) }
                room.parts.sides.keep();
                cx.notify();
            }))).into_any_element()
    }
    /// The last row of a list with more in it than it shows.
    pub(super) fn more_line(&mut self, key: &str, more: usize, light: &Entity<RowLight>, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let open = self.parts.sides.wide.contains(key);
        let of = key.to_owned();
        row(light, SharedString::from(format!("more-{key}"))).h(px(PART)).flex().flex_none().items_center().gap(px(5.0)).px(px(EDGE)).rounded(corner::ROW).cursor_pointer()
            .text_size(text::NOTE).font_weight(FontWeight::MEDIUM).text_color(crate::scenery::quiet_ink(&l, cx)).hover(|s| s.text_color(l.ink.opacity(0.9)))
            .child(if open { t!("Ver menos").to_owned() } else { tf!("Ver más ({more})", more = more) })
            .child(Chevron::new(format!("v{key}"), open).down().size(8.0).ink(crate::scenery::quiet_ink(&l, cx)))
            .on_click(cx.listener(move |room, _, _, cx| { if !room.parts.sides.wide.remove(&of) { room.parts.sides.wide.insert(of.clone()); } cx.notify(); }))
            .into_any_element()
    }
}
/// A small button of a row: it lights under the pointer and sinks.
fn tool(id: SharedString, name: &'static str, tip: impl Into<SharedString>, cx: &App) -> crate::feel::Tap {
    let (l, tip) = (Look::of(cx), tip.into());
    crate::feel::tap(id, move |p, _, _| div().size(relative(p.scale)).flex().items_center().justify_center().rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.12 * p.light)).child(icon(name).size(px(16.0 * p.scale)).text_color(l.soft)))
        .size(px(22.0)).says(tip.clone(), "").aria_label(tip)
}
/// What a conversation is, in a small icon that leads to it. It takes the room of the icon alone, though the finger has a bit more,
/// and keeps the press from the row under it, which would open the conversation or start to drag it.
fn sign(id: SharedString, name: &'static str, tip: impl Into<SharedString>, cx: &App) -> crate::feel::Tap {
    let (l, tip) = (Look::of(cx), tip.into());
    crate::feel::tap(id, move |p, _, _| div().size_full().flex().items_center().justify_center().child(glyph(name, 14.0 * p.scale, tint(l.faint, l.ink, p.light))))
        .size(px(18.0)).m(px(-2.0)).says(tip.clone(), "").aria_label(tip).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}
/// A full circle with a sign in it, as the filled marks of the Mac.
/// How a conversation is, in a drawing.
pub fn state_mark(id: &str, status: &Status, cx: &App) -> AnyElement {
    state_mark_shape(id, status, crate::speech::matrix::Shape::Thinking, cx)
}
/// Same as `state_mark`, with the form of the matrix for what the conversation is doing.
pub fn state_mark_shape(id: &str, status: &Status, shape: crate::speech::matrix::Shape, cx: &App) -> AnyElement {
    let l = Look::of(cx);
    match status {
        Status::Working => crate::speech::matrix::dots(SharedString::from(format!("matrix {id}")), l.ink, shape).into_any_element(),
        Status::Waiting => glyph("hand", 14.0, l.ink).into_any_element(),
        Status::Ready => badge("check", green(&l, cx).opacity(0.88), l.paper).into_any_element(),
        Status::Failed => badge("x", orange(&l, cx), l.paper).into_any_element(),
        Status::Idle => div().into_any_element(),
    }
}
fn badge(name: &str, ground: Hsla, ink: Hsla) -> Div { div().size(px(13.0)).flex_none().flex().items_center().justify_center().rounded_full().bg(ground).child(glyph(name, 10.0, ink)) }

/// What appears in the place of something else comes in with a short fade.
pub(super) fn fade_in(id: SharedString, what: Div, cx: &App) -> AnyElement {
    if cx.reduce_motion() { return what.into_any_element(); }
    what.with_animation(id, Animation::new(std::time::Duration::from_millis(140)).with_easing(ease_out), |d, t| d.opacity(t)).into_any_element()
}
