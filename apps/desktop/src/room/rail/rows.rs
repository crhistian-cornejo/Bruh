//! The rows of the bar, as `RailLines.swift`: a conversation and what it is doing, the name of a project or of a part, the line
//! that shows more, the question before erasing and what an erased one leaves behind.
use crate::speech::tip::Named as _;
use super::{*, drag::{Carried, Shelf, carried, mark_line}};
use crate::{feel::{Moving, RowLight, fold, row, tint}, sides::{geometry::{EDGE, ICON, PAIR, PART, ROW}, Gone, SLIM_CARD, TALL_CARD, dust, list::{ago, initials, place, tone}, logo}};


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

impl Room {
    pub(super) fn chat_row(&mut self, e: &Entry, listed: bool, light: &Entity<RowLight>, cx: &mut Context<Self>) -> AnyElement {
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
            return div().h(px(if listed { PAIR } else { ROW })).mb(px(1.0)).px(px(EDGE)).flex().items_center().rounded(corner::ROW).bg(l.ink.opacity(0.07)).text_size(text::BODY).font_weight(FontWeight::MEDIUM)
                .on_key_down(cx.listener(|room, ev: &KeyDownEvent, _, cx| if ev.keystroke.key == "escape" { room.parts.sides.renaming = None; cx.notify(); }))
                .child(Input::new(&field).appearance(false).px_0().text_size(text::BODY)).into_any_element();
        }
        // Only while it is what is seen: with the inbox or another page open, that one is the place.
        let current = self.parts.stage.page == crate::stage::Page::Chat && self.chat.as_ref() == Some(&id);
        // The other half of a divided chat is painted too, fainter: both are on screen and one has the keyboard.
        let beside = self.parts.stage.page == crate::stage::Page::Chat && self.beside(&id);
        let hot = s.hot.as_deref() == Some(&id);
        let working = e.status == Status::Working;
        let alert = list::needs_attention(&e.status);
        let erasable = hot && !working;
        let name = div().flex_1().min_w_0().truncate().text_size(text::BODY).when(current || alert, |d| d.font_weight(FontWeight::MEDIUM))
            .text_color(if current || beside || hot || working || alert { l.ink } else if e.done.is_some() { crate::scenery::quiet_ink(&l, cx) } else { l.ink.opacity(0.82) }).child(crate::decode::name(&id, e.title.clone()));
        let mark: AnyElement = match e.status {
            Status::Idle if e.pinned => glyph("pin", 12.0, l.faint).into_any_element(),
            Status::Idle if listed => div().text_size(text::SMALL).text_color(l.faint).child(ago(e.updated, now())).into_any_element(),
            Status::Idle => div().w(px(14.0)).into_any_element(),
            Status::Waiting => div().size(px(17.0)).flex_none().rounded_full().bg(l.ink).flex().items_center().justify_center().child(glyph("hand", 12.0, l.paper)).into_any_element(),
            Status::Ready => glyph("check", 14.0, green(&l, cx)).into_any_element(),
            Status::Working => {
                let shape = self.desk.read(|s| crate::speech::matrix::Shape::from_chat(s, &id));
                state_mark_shape(&id, &e.status, shape, cx)
            }
            _ => state_mark(&id, &e.status, cx),
        };
        // The done ones rest whole: their time and their second line were brighter than their name.
        let rest = if e.done.is_some() && !current && !hot && !crate::scenery::on_place(cx) { 0.7 } else { 1.0 };
        // Under the pointer the pin, archive and trash tools take its place, and it keeps its room so that nothing in the row moves.
        let trailing = div().min_w(px(if erasable { 58.0 } else { 14.0 })).flex().justify_end().items_center().opacity(if erasable { 0.0 } else { rest }).map(|d| if erasable { d.child(crate::pane::spark::inside(mark)) } else { d.child(mark) });
        let signs = div().flex().gap(px(4.0))
            .when(e.alone, |d| d.child(sign(SharedString::from(format!("auto{id}")), "calendar-clock", t!("Ver las automatizaciones"), cx)
                .on_click(cx.listener(|room, _, window, cx| { cx.stop_propagation(); crate::stage::open(room, Page::Automations, window, cx); }))))
            .when(e.apart, |d| { let of = id.clone(); d.child(sign(SharedString::from(format!("copy{id}")), "git-branch", t!("Trabaja en su propia copia. Ver los cambios"), cx)
                .on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); room.show(Some(of.clone()), window, cx); crate::review::open(room, None, None, cx); }))) });
        let fold = crate::crew::hang::fold(self, &id, cx);
        let inside = if listed {
            let project = e.project.clone();
            // What Antigravity lends from Anthropic is Claude, with its mark, as the chat says it.
            let lent = e.client.is_some_and(|c| bruh_core::catalog::lent(c, &e.model));
            let logo_of = e.client.map(|c| crate::speech::brand::maker(Some(c), &e.model, 13.0));
            // Every row has its two lines, so that the list keeps one step. With no project the second one says who answers.
            let (chip, under, end) = match (&project, e.client) {
                (None, Some(client)) => (div().size(px(15.0)).flex_none().flex().items_center().justify_center().children(logo_of).into_any_element(), if lent { "Claude".to_owned() } else { client.name().to_owned() }, None),
                _ => (self.chip_of(project.as_deref(), cx), place(project.as_deref()), logo_of),
            };
            div().h(px(PAIR)).flex().flex_col().justify_center().gap(px(3.0))
                .child(div().h(px(16.0)).flex().items_center().gap(px(6.0)).child(name).child(trailing))
                .child(div().h(px(15.0)).flex().items_center().gap(px(5.0)).opacity(rest).child(chip)
                    .child(div().flex_1().min_w_0().truncate().text_size(text::SMALL).text_color(l.soft).child(under)).child(signs).children(fold).children(end))
        } else {
            div().child(div().h(px(ROW)).flex().items_center().gap(px(6.0)).child(name).child(signs).children(fold).child(trailing))
        };
        // Under its conversation it steps in, with the mark of where it hangs from.
        let inside = if e.under { div().flex().items_center().gap(px(7.0)).child(glyph("corner-down-right", 12.0, l.faint)).child(inside.flex_1().min_w_0()) } else { inside };
        let (show, over, ask, pinned) = (id.clone(), id.clone(), self.risky.as_ref() == Some(&id), e.pinned);
        let (menu_of, aim, dropped, held) = (id.clone(), id.clone(), e.clone(), carried(&id, &e.title));
        let passing = crate::scenery::passing(self, &id, if listed { "listed" } else { "rail" }, 9.0, cx);
        let line = row(light, SharedString::from(format!("r{id}"))).px(px(EDGE)).rounded(corner::ROW).cursor_pointer().when(current, |d| d.bg(l.ink.opacity(0.09))).when(beside, |d| d.bg(l.ink.opacity(0.045)))
            .active(|s| s.bg(l.ink.opacity(0.12)))
            .when(current, |d| d.child(crate::finish::raised(9.0, 1.0, &l)))
            .children(passing).children((self.tied() && (current || beside)).then(|| crate::room::bond::tie(self.ends(), beside as usize))).child(inside)
            .on_click(cx.listener(move |room, _, window, cx| room.show(Some(show.clone()), window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |room, ev: &MouseDownEvent, window, cx| { cx.stop_propagation(); room.chat_menu(&menu_of, ev.position, window, cx); }))
            .on_drag(held, |held, _, _, cx| cx.new(|_| held.clone()))
            .when(!listed || pinned, |d| d.on_drag_move::<Carried>(cx.listener(move |room, ev: &DragMoveEvent<Carried>, _, cx| room.aim(&aim, ev, cx))))
            .on_drop(cx.listener(move |room, held: &Carried, _, cx| room.drop_on(&held.id, &dropped, listed, cx)));
        let aimed = (!listed || pinned) && self.aimed(&id, cx);
        let buttons = erasable.then(|| {
            let (pin, arch, bin) = (id.clone(), id.clone(), id.clone());
            let what = div().absolute().right(px(4.0)).top(px(if listed { 3.0 } else { 4.0 })).flex()
                .child(tool(SharedString::from(format!("pin{id}")), if pinned { "pin-off" } else { "pin" }, if pinned { t!("Desanclar") } else { t!("Anclar arriba") }, cx).on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); room.pin(&pin, cx) })))
                .child(tool(SharedString::from(format!("arch{id}")), "archive", t!("Archivar conversación"), cx).on_click(cx.listener(move |room, _, window, cx| { cx.stop_propagation(); room.archive_chat(&arch, false, window, cx); })))
                .child(tool(SharedString::from(format!("bin{id}")), "trash", t!("Borrar conversación"), cx).on_click(cx.listener(move |room, _, _, cx| { cx.stop_propagation(); room.parts.sides.erasing = Some(bin.clone()); cx.notify(); })));
            if cx.reduce_motion() { what.into_any_element() } else { what.with_animation(SharedString::from(format!("in{id}")), Animation::new(std::time::Duration::from_millis(130)).with_easing(ease_out), |d, t| d.opacity(t)).into_any_element() }
        });
        let whole = div().id(SharedString::from(format!("w{id}"))).relative().flex().flex_col().pb(px(1.0))
            .on_hover(cx.listener(move |room, on: &bool, _, cx| {
                let s = &mut room.parts.sides;
                if *on { s.hot = Some(over.clone()); } else if s.hot.as_deref() == Some(over.as_str()) { s.hot = None; }
                cx.notify();
            }))
            .child(line).children(buttons).when(aimed, |d| d.child(mark_line(l.ink)))
            .when(ask, |d| d.child(self.still_has_changes(&id, cx)))
            .into_any_element();
        crate::crew::hang::under(self, &e.id, whole, light, cx)
    }
    /// The question before erasing, in the narrow bar or in the page. Its width is measured, to draw it again for its dust.
    pub(super) fn confirm_card(&mut self, id: &str, slim: bool, interactive: bool, cx: &mut Context<Self>) -> Div {
        let l = Look::of(cx);
        let red = crate::sides::red(cx);
        let width = if slim { self.parts.sides.slim_width.clone() } else { self.parts.sides.page_width.clone() };
        let pill = |key: &str, words: &'static str, destructive: bool| {
            let (rest, hover, ink) = if destructive { (red, red.opacity(0.86), white()) } else { (l.ink.opacity(0.09), l.ink.opacity(0.14), l.ink) };
            div().id(SharedString::from(format!("{key}-{id}"))).h(px(24.0)).flex().flex_none().items_center().justify_center().rounded_full().px(px(if destructive { 10.0 } else { 9.0 })).when(slim, |d| d.flex_1())
                .bg(rest).text_color(ink).text_size(text::NOTE).font_weight(if destructive { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).child(words)
                .when(interactive, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
        };
        let (erase, keep) = (id.to_owned(), pill("keep", t!("Cancelar"), false));
        let keep = keep.when(interactive, |d| d.on_click(cx.listener(|room, _, _, cx| { (room.parts.sides.erasing, room.parts.sides.asking) = (None, None); cx.notify(); })));
        let yes = pill("erase", t!("Borrar"), true).when(interactive, |d| d.on_click(cx.listener(move |room, _, window, cx| room.start_erase(&erase, window, cx))));
        // The stroke goes over the edge in the Mac and takes its place here: one point less inside.
        let card = div().relative().rounded(corner::TILE).bg(red.opacity(0.08)).border_1().border_color(red.opacity(0.22))
            .when(interactive, |d| d.child(canvas(move |b, window, _| { let w = f32::from(b.size.width) + 2.0; if (width.get() - w).abs() > 0.5 { width.set(w); window.request_animation_frame(); } }, |_, _, _, _| {}).absolute().inset_0()));
        if slim {
            card.h(px(SLIM_CARD)).p(px(7.0)).flex().flex_col().gap(px(7.0))
                .child(div().truncate().text_size(text::NOTE).line_height(px(15.0)).font_weight(FontWeight::MEDIUM).child(bruh_lang::tr(dust::ASK_SLIM)))
                .child(div().flex().gap(px(6.0)).child(keep).child(yes))
        } else {
            card.h(px(TALL_CARD)).px(px(8.0)).flex().items_center().gap(px(8.0))
                .child(div().min_w_0().truncate().text_size(text::BODY).font_weight(FontWeight::MEDIUM).child(bruh_lang::tr(dust::ASK)))
                .child(div().flex_1().min_w(px(4.0))).child(keep).child(yes)
        }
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
        // One raised mark, as wide as the icon column so its relief is seen, lines up with the thread guide.
        let mark = self.chip_sized(project.as_deref(), ICON, cx);
        let toggle = crate::feel::stir(SharedString::from(format!("f{key}")), div().id(SharedString::from(format!("f{key}"))).flex_1().min_w_0().h_full().flex().items_center().gap(px(EDGE)).cursor_pointer()
            .child(div().w(px(ICON)).flex().flex_none().justify_center().child(mark))
            .child(div().min_w_0().truncate().text_size(text::BODY).font_weight(FontWeight::MEDIUM).child(name.clone()))
            .child(div().opacity(if count > 0 && (hot || folded) { 1.0 } else { 0.0 }).child(Chevron { key: format!("c{key}").into(), open: !folded, color: l.faint }))
            .child(div().flex_1())
            .when(folded && !hot && count > 0, |d| d.child(div().flex_none().text_size(text::NOTE).text_color(l.soft).child(count.to_string())))
            // One with nothing in it has nothing to fold: it starts its first conversation.
            .on_click(cx.listener(move |room, _, window, cx| { if count == 0 { return room.begin_in(Some(turn.clone()), window, cx); } room.parts.sides.marks.flip(&turn); room.parts.sides.keep(); cx.notify(); })));
        // A new thread is always one click away. The canvas and the rest come out beside it under the pointer.
        let starts = |id: &str, icon, says: String, cx: &App| tool(format!("{id}{key}").into(), icon, says, cx);
        let (fresh, board) = (project.clone(), project.clone());
        let thread = starts("new-thread-", "square-pen", if project.is_none() { t!("Chat nuevo").to_owned() } else { tf!("Hilo nuevo en {name}", name = name) }, cx)
            .on_click(cx.listener(move |room, _, window, cx| room.begin_in(fresh.clone(), window, cx)));
        let canvas = hot.then(|| starts("new-canvas-", "shapes", if project.is_none() { t!("Lienzo nuevo").to_owned() } else { tf!("Lienzo nuevo en {name}", name = name) }, cx)
            .on_click(cx.listener(move |room, _, _, cx| crate::canvas::start_one(room, board.clone(), cx))));
        let rest = project.clone().filter(|_| hot).map(|p| self.project_more(p, cx));
        let (aim, at, aimed) = (spot.clone(), project.clone(), self.aimed(&spot, cx));
        let over = spot.clone();
        let shelf = Shelf { key: key.clone(), name: name.clone().into() };
        div().id(SharedString::from(spot)).relative().h(px(ROW)).mt(px(6.0)).flex_none().flex().items_center().px(px(EDGE))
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
            .child(div().flex_none().ml(px(4.0)).mr(px(-3.0)).flex().items_center().gap(px(2.0)).children(rest).children(canvas).child(thread))
            .into_any_element()
    }
    /// The name of a part of the list, with how many it has. With something to fold, a click folds it.
    pub(super) fn section(&mut self, key: &'static str, words: &'static str, count: usize, folded: Option<bool>, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let accepts = matches!(key, "pins" | "active");
        let aimed = accepts && self.aimed(key, cx);
        div().id(key).h(px(PART)).flex_none().flex().items_center().gap(px(5.0)).px(px(EDGE)).rounded(corner::ROW).text_color(l.soft).when(aimed, |d| d.bg(l.ink.opacity(0.07)))
            .when(accepts, |d| d.on_drag_move::<Carried>(cx.listener(move |room, ev: &DragMoveEvent<Carried>, _, cx| room.aim(key, ev, cx)))
                .on_drop(cx.listener(move |room, held: &Carried, _, cx| room.drop_on_part(&held.id, key, cx))))
            .child(div().text_size(text::NOTE).font_weight(FontWeight::MEDIUM).child(words))
            .when(count > 0, |d| d.child(div().text_size(text::SMALL).text_color(l.faint).child(count.to_string())))
            .when_some(folded, |d, shut| d.cursor_pointer().child(div().opacity(if shut || crate::scenery::on_place(cx) { 1.0 } else { 0.55 }).child(Chevron { key: format!("s{key}").into(), open: !shut, color: l.faint })).on_click(cx.listener(move |room, _, _, cx| {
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
            .child(Turn { key: format!("v{key}").into(), name: "chevron-down", at: if open { -std::f32::consts::PI } else { 0.0 }, opening: open, size: 8.0, color: crate::scenery::quiet_ink(&l, cx) })
            .on_click(cx.listener(move |room, _, _, cx| { if !room.parts.sides.wide.remove(&of) { room.parts.sides.wide.insert(of.clone()); } cx.notify(); }))
            .into_any_element()
    }
}
/// A small button of a row: it lights under the pointer and sinks.
fn tool(id: SharedString, name: &'static str, tip: impl Into<SharedString>, cx: &App) -> crate::feel::Tap {
    let (l, tip) = (Look::of(cx), tip.into());
    crate::feel::tap(id, move |p, _, _| div().size(relative(p.scale)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(0.12 * p.light)).child(icon(name).size(px(16.0 * p.scale)).text_color(l.soft)))
        .size(px(22.0)).says(tip.clone(), "").aria_label(tip)
}
/// What a conversation is, in a small icon that leads to it. It takes the room of the icon alone, though the finger has a bit more,
/// and keeps the press from the row under it, which would open the conversation or start to drag it.
fn sign(id: SharedString, name: &'static str, tip: &'static str, cx: &App) -> crate::feel::Tap {
    let l = Look::of(cx);
    crate::feel::tap(id, move |p, _, _| div().size_full().flex().items_center().justify_center().child(glyph(name, 14.0 * p.scale, tint(l.faint, l.ink, p.light))))
        .size(px(18.0)).m(px(-2.0)).says(tip, "").aria_label(tip).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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

/// An icon that turns from one angle to another with the spring of what folds.
#[derive(IntoElement)]
struct Turn { key: SharedString, name: &'static str, at: f32, opening: bool, size: f32, color: Hsla }
impl RenderOnce for Turn {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let angle = window.use_keyed_state(ElementId::Name(self.key), cx, |_, _| Moving::new(self.at));
        let still = cx.reduce_motion();
        let (value, moving) = angle.update(cx, |a, _| { if still { a.jump(self.at) } else { a.to(self.at, fold(self.opening)) } (a.value(), a.moving()) });
        if moving { window.request_animation_frame(); }
        icon(self.name).size(px(self.size)).text_color(self.color).rotate(radians(value))
    }
}
#[derive(IntoElement)]
pub(crate) struct Chevron { pub key: SharedString, pub open: bool, pub color: Hsla }
impl RenderOnce for Chevron {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement { Turn { key: self.key, name: "chevron-right", at: if self.open { std::f32::consts::FRAC_PI_2 } else { 0.0 }, opening: self.open, size: 8.0, color: self.color } }
}
