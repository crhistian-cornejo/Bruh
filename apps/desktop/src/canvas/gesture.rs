//! What the hand does on the surface (`CanvasPage.swift`): choose, move and resize pieces, move the view, draw a new place, pull a
//! connection, pick an element of a design, zoom, and the keys. The geometry is in `bruh_core::board::arrange`.
use super::{bar, clipboard, handles, inspector, menus, studio::{Pick, Plan}, surface::{self, Area}, *};
use crate::room::Room;
use bruh_core::board::{Area as Workshop, Kind, Piece, arrange::{self, Guide, Handle, Rect, Step}, design::Format};

/// What a press on empty ground does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tool { #[default] Select, Hand, Frame }

pub enum Drag {
    Pan { last: (f32, f32) },
    /// `ids`: all that goes with it. `selected`: it was already the chosen one when it was pressed.
    Move { id: String, ids: Vec<String>, from: (f32, f32), dx: f64, dy: f64, copy: bool, moved: bool, selected: bool, guides: Vec<Guide> },
    /// A handle of the selection pulled: the boxes as they were and as they are now.
    Resize { handle: Handle, from: (f32, f32), ids: Vec<String>, was: Vec<Rect>, now: Vec<Rect>, moved: bool },
    Link { from: String, at: (f32, f32), moved: bool },
    Draw { from: (f64, f64), to: (f64, f64), start: (f32, f32), moved: bool },
    /// A marquee: what it touches is chosen as it goes. `had`: what was chosen before, kept with Shift.
    Around { from: (f32, f32), to: (f32, f32), moved: bool, had: Vec<String> },
}
impl Drag {
    /// Pieces are being placed: nothing floats over them meanwhile.
    pub fn arranging(&self) -> bool { matches!(self, Drag::Move { moved: true, .. } | Drag::Resize { moved: true, .. } | Drag::Around { moved: true, .. }) }
}

fn local(room: &Room, at: Point<Pixels>) -> (f32, f32) { let o = room.parts.canvas.ui.bounds.origin; (f32::from(at.x - o.x), f32::from(at.y - o.y)) }
fn within(at: (f32, f32), r: Area) -> bool { at.0 >= r.0 && at.0 <= r.0 + r.2 && at.1 >= r.1 && at.1 <= r.1 + r.3 }
/// The piece under a point, the topmost first. Its name counts as part of it. A hidden one is not there; a locked one only if `locked`.
fn under(room: &Room, at: (f32, f32), locked: bool) -> Option<String> {
    let s = room.parts.canvas.studio.as_ref()?;
    let view = room.parts.canvas.ui.camera.view();
    s.board.pieces.iter().rev().filter(|p| !p.hidden && (locked || !p.locked)).find(|p| { let (x, y, w, h) = surface::rect(view, p); within(at, (x, y, w, h)) || within(at, (x, y - 22.0, w.max(48.0).min(p.name.chars().count() as f32 * 7.0 + 20.0), 22.0)) }).map(|p| p.id.clone())
}
/// What the hand can take.
pub fn hit(room: &Room, at: (f32, f32)) -> Option<String> { under(room, at, false) }
/// The handle of the piece under the pointer or of the chosen one, if the point is on it.
fn port(room: &Room, at: (f32, f32)) -> Option<String> {
    let s = room.parts.canvas.studio.as_ref()?;
    let view = room.parts.canvas.ui.camera.view();
    let shown = [room.parts.canvas.ui.hover.as_deref(), s.pick.as_ref().map(|p| p.piece.as_str())];
    s.board.pieces.iter().rev().filter(|p| p.kind != Kind::Film && !p.hidden && shown.contains(&Some(p.id.as_str()))).find(|p| {
        let (x, y, w, h) = surface::rect(view, p);
        within(at, (x + w + 6.0, y + h / 2.0 - 13.0, 26.0, 26.0))
    }).map(|p| p.id.clone())
}
/// The smallest element of the design under the point, in the world.
fn element_at(room: &Room, piece: &Piece, at: (f32, f32)) -> Option<usize> {
    let (x, y) = room.parts.canvas.ui.camera.view().world(at.0, at.1);
    room.parts.canvas.ui.shots.at(&piece.id, x - piece.x, y - piece.y)
}

fn down(room: &mut Room, e: &MouseDownEvent, window: &mut Window, cx: &mut Context<Room>) {
    // What was typed in a field goes to what it was typed for, before the selection changes under it.
    inspector::commit(room, cx);
    if let Some(focus) = room.parts.canvas.ui.focus.clone() { focus.focus(window, cx); }
    let at = local(room, e.position);
    let view = room.parts.canvas.ui.camera.view();
    if e.button == MouseButton::Right {
        let found = under(room, at, true);
        let Some(s) = &mut room.parts.canvas.studio else { return };
        if !s.ready { return; }
        let entries = match &found {
            Some(id) if s.many.contains(id) => menus::group(room, None, cx),
            Some(id) => { let id = id.clone(); s.select(Some(Pick::of(&id))); menus::actions(room, &id, cx) }
            None => { let w = view.world(at.0, at.1); menus::offers(room, None, Some(w), cx) }
        };
        crate::typing::menu::open(entries, Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
        cx.notify();
        return;
    }
    let (space, tool) = (room.parts.canvas.ui.space, room.parts.canvas.ui.tool);
    let pan = e.button == MouseButton::Middle || space || tool == Tool::Hand;
    let linking = (!pan).then(|| port(room, at)).flatten();
    let handle = (!pan && linking.is_none()).then(|| handles::under(room, at)).flatten();
    let hit = hit(room, at);
    let Some(s) = &mut room.parts.canvas.studio else { return };
    if !s.ready { return; }
    let w = view.world(at.0, at.1);
    let drag = if pan { Drag::Pan { last: at } }
        else if let Some(from) = linking { Drag::Link { from, at, moved: false } }
        else if let Some(handle) = handle {
            let ids = s.chosen();
            let was = s.rects(&ids);
            Drag::Resize { handle, from: at, ids, now: was.clone(), was, moved: false }
        } else if tool == Tool::Frame { Drag::Draw { from: w, to: w, start: at, moved: false } }
        else if let Some(id) = hit {
            if e.modifiers.shift { s.also(&id); cx.notify(); return; }
            if e.click_count == 2 { s.enter(&id); room.parts.canvas.ui.drag = None; cx.notify(); return; }
            let selected = s.pick.as_ref().is_some_and(|p| p.piece == id);
            if !selected && !s.many.contains(&id) { s.select(Some(Pick::of(&id))); }
            let ids = s.loose(&s.chosen());
            Drag::Move { id, ids, from: at, dx: 0.0, dy: 0.0, copy: e.modifiers.alt, moved: false, selected, guides: vec![] }
        } else {
            let had = if e.modifiers.shift { s.chosen() } else { s.select(None); s.plan = None; vec![] };
            Drag::Around { from: at, to: at, moved: false, had }
        };
    room.parts.canvas.ui.drag = Some(drag);
    cx.notify();
}

fn dragged(room: &mut Room, e: &MouseMoveEvent, cx: &mut Context<Room>) {
    let at = local(room, e.position);
    let view = room.parts.canvas.ui.camera.view();
    let state = &mut room.parts.canvas;
    let Some(s) = &mut state.studio else { return };
    let ui = &mut state.ui;
    let camera = &mut ui.camera;
    let far = |a: (f32, f32), b: (f32, f32), least: f32| (a.0 - b.0).hypot(a.1 - b.1) > least;
    let by = |from: (f32, f32)| (((at.0 - from.0) / view.z) as f64, ((at.1 - from.1) / view.z) as f64);
    match &mut ui.drag {
        Some(Drag::Pan { last }) => { camera.pan(at.0 - last.0, at.1 - last.1); *last = at; }
        Some(Drag::Move { ids, from, dx, dy, moved, guides, .. }) => {
            *moved |= far(at, *from, 4.0);
            if !*moved { return; }
            let Some(group) = arrange::bounds(&s.rects(ids)) else { return };
            let others: Vec<Rect> = s.board.pieces.iter().filter(|o| !o.hidden && !ids.contains(&o.id)).map(|o| (o.x, o.y, o.w, o.h)).collect();
            let d = by(*from);
            let (to, lines) = arrange::snap(&others, (group.0 + d.0, group.1 + d.1, group.2, group.3), 6.0 / view.z as f64);
            (*dx, *dy, *guides) = (to.0 - group.0, to.1 - group.1, lines);
        }
        Some(Drag::Resize { handle, from, ids, was, now, moved }) => {
            *moved |= far(at, *from, 2.0);
            let Some(group) = arrange::bounds(was) else { return };
            // A picture or a clip is never squashed.
            let keep = e.modifiers.shift || ids.iter().any(|id| s.board.piece(id).is_some_and(Piece::made));
            let to = arrange::resize(group, *handle, by(*from), keep, arrange::LEAST);
            *now = arrange::scale(was, group, to);
        }
        Some(Drag::Link { at: now, moved, .. }) => { *moved |= far(at, *now, 4.0); *now = at; }
        Some(Drag::Around { from, to, moved, had }) => {
            *moved |= far(at, *from, 4.0);
            *to = at;
            if !*moved { return; }
            let marquee = arrange::between(view.world(from.0, from.1), view.world(to.0, to.1));
            let mut all = had.clone();
            for p in &s.board.pieces { if !p.hidden && !p.locked && !all.contains(&p.id) && arrange::touches((p.x, p.y, p.w, p.h), marquee) { all.push(p.id.clone()); } }
            if all != s.chosen() { s.choose(all); }
        }
        Some(Drag::Draw { to, start, moved, .. }) => { *moved |= far(at, *start, 6.0); *to = view.world(at.0, at.1); }
        None => return,
    }
    cx.notify();
}

fn up(room: &mut Room, e: &MouseUpEvent, window: &mut Window, cx: &mut Context<Room>) {
    let at = local(room, e.position);
    let Some(drag) = room.parts.canvas.ui.drag.take() else { return };
    let view = room.parts.canvas.ui.camera.view();
    let over = hit(room, at);
    match drag {
        Drag::Pan { .. } | Drag::Around { .. } => {}
        Drag::Move { ids, moved: true, dx, dy, copy, .. } => {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            // With Option it leaves a copy where it is let go.
            if ids.is_empty() {} else if copy { s.twin(&ids, Some((dx, dy))); s.aim = None; } else { s.shift(&ids, dx, dy); }
        }
        Drag::Move { id, moved: false, selected, .. } => {
            let Some(piece) = room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&id)).cloned() else { return };
            let element = (selected && piece.kind == Kind::Page && !piece.html.is_empty()).then(|| element_at(room, &piece, at)).flatten();
            let named = element.and_then(|n| room.parts.canvas.ui.shots.element(&id, n).map(|e| (n, e.tag.clone(), e.name.clone())));
            let Some(s) = &mut room.parts.canvas.studio else { return };
            if s.live.as_deref() != Some(&id) {
                // Pressing on the chosen design chooses what is inside it.
                s.select(Some(match named { Some((n, tag, name)) => Pick { piece: id, n: Some(n), tag, name }, None => Pick::of(&id) }));
            }
        }
        Drag::Resize { ids, now, moved, .. } => {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            if moved { s.reframe(t!("Cambiar el tamaño"), &ids, &now); }
        }
        Drag::Link { from, moved, .. } => {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            match over.filter(|to| *to != from && moved) {
                // Pulled from one of several chosen, all of them go.
                Some(to) => if s.many.contains(&from) && !s.many.contains(&to) { for one in s.many.clone() { s.link(&one, &to); } s.select(Some(Pick::of(&to))); } else { s.link(&from, &to) },
                None => {
                    // Let go on nothing, it offers what can grow out of it.
                    let to = view.world(at.0, at.1);
                    let entries = if s.many.contains(&from) { menus::group(room, None, cx) } else { menus::offers(room, Some(&from), moved.then_some(to), cx) };
                    crate::typing::menu::open(entries, Bounds::new(e.position, size(px(1.0), px(1.0))), true, window, cx);
                }
            }
        }
        Drag::Draw { from, to, moved, .. } => {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            let (x, y, w, h) = arrange::between(from, to);
            if moved && w > 60.0 && h > 40.0 {
                s.select(None);
                s.format = Format::of(w);
                s.plan = Some(Plan { kind: Kind::Page, frame: (x.round(), y.round(), w.round(), h.round()), from: None });
                // One frame and back to choosing.
                room.parts.canvas.ui.tool = Tool::Select;
            } else { s.select(None); s.plan = None; }
        }
    }
    cx.notify();
}

/// What is under the pointer while nothing is held.
fn moved(room: &mut Room, e: &MouseMoveEvent, cx: &mut Context<Room>) {
    if room.parts.canvas.ui.drag.is_some() { return; }
    let at = local(room, e.position);
    let busy = room.parts.canvas.ui.space || room.parts.canvas.ui.tool != Tool::Select;
    let hover = if busy { None } else { hit(room, at).or_else(|| port(room, at)) };
    let grip = if busy || port(room, at).is_some() { None } else { handles::under(room, at) };
    let view = room.parts.canvas.ui.camera.view();
    let Some(s) = &room.parts.canvas.studio else { return };
    let aimed = hover.as_ref().and_then(|id| s.board.piece(id)).filter(|p| s.pick.as_ref().is_some_and(|k| k.piece == p.id) && p.kind == Kind::Page && !s.busy(&p.id) && s.live.is_none())
        .and_then(|p| element_at(room, p, at));
    // A connection answers near its line, and keeps its button while the pointer is on it.
    let still: Vec<std::borrow::Cow<Piece>> = s.board.pieces.iter().filter(|p| !p.hidden).map(std::borrow::Cow::Borrowed).collect();
    let near = |from: &str, to: &str| {
        let (a, b) = (s.board.piece(from).filter(|p| !p.hidden)?, s.board.piece(to).filter(|p| !p.hidden)?);
        let c = surface::wire(view, &still, a, b);
        let mid = surface::along(&c, 0.5);
        let close = (0..=40).any(|i| { let p = surface::along(&c, i as f32 / 40.0); (p.0 - at.0).hypot(p.1 - at.1) <= 8.0 });
        Some(close || (mid.0 - at.0).hypot(mid.1 - at.1) <= 13.0)
    };
    let wire = if hover.is_some() || grip.is_some() || busy { None } else { s.board.links.iter().find(|w| near(&w.from, &w.to) == Some(true)).map(|w| (w.from.clone(), w.to.clone())) };
    let ui = &mut room.parts.canvas.ui;
    if ui.hover != hover || ui.aimed != aimed || ui.wire != wire || ui.grip != grip { (ui.hover, ui.aimed, ui.wire, ui.grip) = (hover, aimed, wire, grip); cx.notify(); }
}

fn wheel(room: &mut Room, e: &ScrollEvent, cx: &mut Context<Room>) {
    let at = local(room, e.position);
    let d = e.delta.pixel_delta(px(16.0));
    let (dx, dy) = (f32::from(d.x), f32::from(d.y));
    let camera = &mut room.parts.canvas.ui.camera;
    if e.modifiers.control || e.modifiers.platform {
        let k = if e.modifiers.control { 0.011 } else { 0.004 };
        let to = camera.view().zoomed(at, (dy * k).exp());
        camera.set(to);
    } else if e.modifiers.shift && dx == 0.0 { camera.pan(dy, 0.0) } else { camera.pan(dx, dy) }
    cx.notify();
}
fn pinch(room: &mut Room, e: &PinchEvent, cx: &mut Context<Room>) {
    let at = local(room, e.position);
    let camera = &mut room.parts.canvas.ui.camera;
    let to = camera.view().zoomed(at, 1.0 + e.delta);
    camera.set(to);
    cx.notify();
}

/// Lets go of what is held without changing anything.
fn cancel(room: &mut Room) -> bool {
    match room.parts.canvas.ui.drag.take() {
        Some(Drag::Around { had, .. }) => { if let Some(s) = &mut room.parts.canvas.studio { s.choose(had); } true }
        other => other.is_some(),
    }
}

fn key(room: &mut Room, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Room>) {
    // What is being written is the field's.
    if !room.parts.canvas.ui.focus.as_ref().is_some_and(|f| f.is_focused(window)) { return; }
    let k = &e.keystroke;
    let command = if cfg!(target_os = "macos") { k.modifiers.platform } else { k.modifiers.control };
    let shift = k.modifiers.shift;
    let step = if shift { 10.0 } else { 1.0 };
    // With a film open its keys are its own.
    if !command && super::editor::open(room).is_some() && super::editor::key(room, k.key.as_str(), cx) { return cx.stop_propagation(); }
    if room.parts.canvas.studio.as_ref().is_none_or(|s| s.open.is_some() && k.key != "escape") { return; }
    if !command && k.key == "escape" {
        if cancel(room) || std::mem::take(&mut room.parts.canvas.ui.tool) != Tool::Select { cx.stop_propagation(); return cx.notify(); }
    }
    let design = room.parts.canvas.studio.as_ref().is_some_and(|s| s.board.area() == Workshop::Design);
    // A key that is not held for the hand waits while it is on a piece.
    if room.parts.canvas.ui.drag.is_some() && k.key != "space" { return; }
    // Some keyboards give the sign of a shifted number and not the number: «!» for 1, «@» or «"» for 2.
    let done = if !command && (k.key == "!" || shift && k.key == "1") { bar::fit_all(room, cx); true }
    else if !command && (k.key == "@" || k.key == "\"" || shift && k.key == "2") { bar::fit_chosen(room, cx); true }
    else {
        let Some(s) = &mut room.parts.canvas.studio else { return };
        let picked = s.pick.clone();
        match (command, k.key.as_str()) {
            (false, "space") => { room.parts.canvas.ui.space = true; true }
            (false, "escape") => {
                if s.pick.as_ref().is_some_and(|p| p.n.is_some()) && s.live.is_none() { let p = s.pick.as_ref().unwrap().piece.clone(); s.select(Some(Pick::of(&p))); }
                else if !s.leave() { room.side = None; }
                true
            }
            (false, "backspace" | "delete") if !s.many.is_empty() => { let all = s.many.clone(); s.erase_all(&all); true }
            (false, "backspace" | "delete") => match &picked { Some(p) if p.n.is_none() => { s.erase(&p.piece); true } _ => false },
            (false, "left" | "right" | "up" | "down") => {
                let all = s.loose(&s.chosen());
                let (dx, dy) = match k.key.as_str() { "left" => (-step, 0.0), "right" => (step, 0.0), "up" => (0.0, -step), _ => (0.0, step) };
                // Held down, it is all one step to undo.
                if e.is_held { s.shift_on(&all, dx, dy) } else { s.shift(&all, dx, dy) }
                !all.is_empty()
            }
            (false, "enter") => match &picked { Some(p) if s.board.piece(&p.piece).is_some_and(|x| x.kind == Kind::Film) => { s.enter(&p.piece); true } _ => false },
            (false, "v") => { room.parts.canvas.ui.tool = Tool::Select; true }
            (false, "h") => { room.parts.canvas.ui.tool = Tool::Hand; true }
            (false, "f") if design => { room.parts.canvas.ui.tool = Tool::Frame; true }
            (false, "]") => { s.restack(Step::Forward); true }
            (false, "[") => { s.restack(Step::Backward); true }
            (true, "]") => { s.restack(Step::Front); true }
            (true, "[") => { s.restack(Step::Back); true }
            (true, "h") if shift => { let all = s.chosen(); let on = !all.iter().all(|id| s.board.piece(id).is_some_and(|p| p.hidden)); s.hide(&all, on); true }
            (true, "l") if shift => { let all = s.chosen(); let on = !all.iter().all(|id| s.board.piece(id).is_some_and(|p| p.locked)); s.lock(&all, on); true }
            (true, "z") => { if shift { s.redo() } else { s.undo() } true }
            (true, "y") => { s.redo(); true }
            (true, "a") => { s.choose_all(); true }
            (true, "d") => { let all = s.chosen(); if !all.is_empty() { s.twin(&all, None); } !all.is_empty() }
            (true, "c") => clipboard::copy(room, cx),
            (true, "=" | "+") => { bar::zoom_by(room, 1.25, cx); true }
            (true, "-") => { bar::zoom_by(room, 0.8, cx); true }
            (true, "0") => { bar::fit_all(room, cx); true }
            (true, "v") => clipboard::paste(room, cx) || super::refs::paste(room, cx),
            (true, "p") => { super::header::present(room, cx); true }
            _ => false,
        }
    };
    if done { cx.stop_propagation(); cx.notify(); }
}

pub fn attach(room: &mut Room, surface: Stateful<Div>, cx: &mut Context<Room>) -> Stateful<Div> {
    let ui = &room.parts.canvas.ui;
    let cursor = match &ui.drag {
        Some(Drag::Pan { .. }) => CursorStyle::ClosedHand,
        Some(Drag::Link { .. }) => CursorStyle::Crosshair,
        Some(Drag::Resize { handle, .. }) => handles::cursor(*handle),
        _ if ui.space || ui.tool == Tool::Hand => CursorStyle::OpenHand,
        _ if ui.tool == Tool::Frame => CursorStyle::Crosshair,
        _ => ui.grip.map_or(CursorStyle::Arrow, handles::cursor),
    };
    let mut surface = surface.cursor(cursor)
        .on_mouse_down(MouseButton::Left, cx.listener(down))
        .on_mouse_down(MouseButton::Middle, cx.listener(down))
        .on_mouse_down(MouseButton::Right, cx.listener(down))
        .on_mouse_move(cx.listener(|room, e: &MouseMoveEvent, _, cx| moved(room, e, cx)))
        .on_scroll(cx.listener(|room, e: &ScrollEvent, _, cx| { cx.stop_propagation(); wheel(room, e, cx) }))
        .on_pinch(cx.listener(|room, e: &PinchEvent, _, cx| pinch(room, e, cx)))
        .on_key_down(cx.listener(key))
        .on_key_up(cx.listener(|room, e: &KeyUpEvent, _, cx| if e.keystroke.key == "space" { room.parts.canvas.ui.space = false; cx.notify(); }));
    if room.parts.canvas.ui.drag.is_some() {
        // Held, the hand is followed wherever it goes.
        let me = cx.entity().downgrade();
        surface = surface.child(canvas(|_, _, _| {}, move |_, _, window, _| {
            let held = me.clone();
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture { let _ = held.update(cx, |room, cx| dragged(room, e, cx)); });
            let done = me.clone();
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| if phase == DispatchPhase::Capture { let _ = done.update(cx, |room, cx| up(room, e, window, cx)); });
        }).absolute().size_0());
    }
    surface
}
