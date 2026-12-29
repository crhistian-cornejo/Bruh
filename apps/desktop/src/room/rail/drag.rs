//! Carrying a conversation of the bar with the pointer: before another one, onto a project or onto the name of a part.
use super::*;

/// What is carried, and its picture while it is.
#[derive(Clone)]
pub(crate) struct Carried { pub id: String, title: SharedString }
impl Render for Carried {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement { capsule(self.title.clone(), cx) }
}
/// A whole project, carried by its name to another place of the list.
#[derive(Clone)]
pub(crate) struct Shelf { pub key: String, pub name: SharedString }
impl Render for Shelf {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement { capsule(self.name.clone(), cx) }
}
/// `.background(.regularMaterial,in:Capsule())`: no edge and no shadow of its own.
fn capsule(words: SharedString, cx: &App) -> Div {
    let l = Look::of(cx);
    div().relative().h(px(28.0)).max_w(px(224.0)).px(px(10.0)).flex().items_center()
        .text_size(px(12.5)).font_weight(FontWeight::MEDIUM).text_color(l.ink).child(crate::frost::frosted(14.0, 0.0, l.paper.l < 0.5, vec![])).child(div().relative().truncate().child(words))
}

/// Where the carried one would go: a row, the name of a project or of a part.
pub(super) fn carried(id: &str, title: &str) -> Carried { Carried { id: id.into(), title: title.to_owned().into() } }

impl Room {
    /// A place says whether what is carried is over it. For the `on_drag_move` of whoever takes it.
    pub(crate) fn aim<T: 'static>(&mut self, key: &str, e: &DragMoveEvent<T>, cx: &mut Context<Self>) {
        let inside = e.bounds.contains(&e.event.position);
        let target = &mut self.parts.sides.target;
        if inside && target.as_deref() != Some(key) { *target = Some(key.into()); cx.notify(); }
        else if !inside && target.as_deref() == Some(key) { *target = None; cx.notify(); }
    }
    /// Whether it is over that place right now.
    pub(crate) fn aimed(&self, key: &str, cx: &App) -> bool { cx.has_active_drag() && self.parts.sides.target.as_deref() == Some(key) }
    /// A project dropped on another takes its place: over it coming from below, under it coming from above.
    pub(super) fn drop_shelf(&mut self, key: &str, onto: &str, cx: &mut Context<Self>) {
        self.parts.sides.target = None;
        self.parts.sides.marks.put(key, onto);
        self.parts.sides.keep();
        cx.notify();
    }
    /// Dropped on a conversation.
    pub(super) fn drop_on(&mut self, id: &str, row: &Entry, listed: bool, cx: &mut Context<Self>) {
        self.parts.sides.target = None;
        // Among the pinned ones there are several projects: each keeps its own.
        if listed && row.pinned { self.parts.sides.marks.pin_before(id, &row.id); self.parts.sides.keep(); }
        // In non-project lists, dropping onto an unpinned row never moves the chat to another project.
        else if listed { if self.parts.sides.marks.pins.iter().any(|p| p == id) { self.pin(id, cx); } }
        else { self.carry(id, Some(&row.id), row.project.as_deref()); }
        cx.notify();
    }
    /// A conversation put before another one, or in a project. From another project, it moves there.
    pub(super) fn carry(&mut self, id: &str, before: Option<&str>, place: Option<&str>) {
        self.parts.sides.target = None;
        self.parts.sides.marks.reopen(id, now());
        let Some(from) = self.desk.read(|s| s.chat(id).map(|c| c.project.clone())) else { return };
        if from.as_deref() != place {
            if self.chat.as_deref() == Some(id) { return; }
            let to = place.map(str::to_owned);
            self.desk.edit(id, move |c| { c.project = to; c.space = None; });
        }
        let shown = self.shown(place);
        self.parts.sides.marks.move_to(id, before, &shown, place.unwrap_or(""));
        self.parts.sides.keep();
    }
    /// The order a project has on screen.
    fn shown(&self, place: Option<&str>) -> Vec<String> {
        let marks = &self.parts.sides.marks;
        let mine = self.entries("").into_iter().filter(|e| e.project.as_deref() == place).collect();
        list::parts(mine, None, |e| marks.rank(&e.id, place.unwrap_or(""))).into_iter().flat_map(|g| g.1).map(|e| e.id).collect()
    }
    /// Dropped on the name of a project, it goes first in it.
    pub(super) fn drop_on_project(&mut self, id: &str, place: Option<&str>, cx: &mut Context<Self>) {
        let first = self.shown(place).into_iter().find(|c| !self.parts.sides.marks.pins.contains(c));
        self.carry(id, first.as_deref(), place);
        cx.notify();
    }
    /// Dropped on the name of a part: pinned or active.
    pub(super) fn drop_on_part(&mut self, id: &str, part: &str, cx: &mut Context<Self>) {
        self.parts.sides.target = None;
        let pinned = self.parts.sides.marks.pins.iter().any(|p| p == id);
        match part {
            "pins" => if !pinned { self.pin(id, cx); },
            "active" => { if pinned { self.pin(id, cx); } self.parts.sides.marks.reopen(id, now()); }
            _ => {}
        }
        self.parts.sides.keep();
        cx.notify();
    }
}
/// The line over a row that would take the carried one before itself.
pub(super) fn mark_line(ink: Hsla) -> Div { div().absolute().top(px(-1.5)).left(px(6.0)).right_0().h(px(2.0)).rounded_full().bg(ink.opacity(0.55)) }
