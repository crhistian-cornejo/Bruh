//! What is on the canvas, what is selected and what is being made (`Atelier.swift`). It draws nothing: the view reads it and every
//! change goes through here, so it can be undone and is kept.
use bruh_core::{board::{Board, Hop, Kind, Piece, Wire, arrange::{self, Align, Axis, Rect, Step}, design::{self, Format}, feeds, history::History}, model::{Engine, id}};
use std::{collections::HashMap, path::PathBuf, sync::Arc};

fn nudge(b: &mut Board, ids: &[String], dx: f64, dy: f64) {
    for id in ids { if let Some(p) = b.piece_mut(id).filter(|p| !p.locked) { p.x += dx; p.y += dy; } }
}
/// What the box under a piece talks about.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Pick { pub piece: String, pub n: Option<usize>, pub tag: String, pub name: String }
impl Pick { pub fn of(piece: &str) -> Pick { Pick { piece: piece.into(), ..Pick::default() } } }
/// What is being made of a piece, or why it could not be.
pub struct Work { pub engine: Option<Engine>, pub status: String, pub bad: bool, pub hand: Option<Arc<bruh_core::hand::Hand>>, /// It is the one that makes the picture or the clip, called by what makes them.
    pub makes: bool }
/// Opened at full size, to use it or to see its code.
#[derive(Clone, PartialEq, Debug)]
pub struct Opened { pub piece: String, pub code: bool }
/// Where the camera has to go once it knows how much room it has.
#[derive(Clone, PartialEq, Debug)]
pub enum Aim { Fit(bool), Piece(String), Pieces(Vec<String>) }

/// The name of a version made by hand, as it is kept.
pub const BY_HAND: &str = "A mano";

pub struct Studio {
    pub home: PathBuf,
    pub board: Board,
    pub history: History,
    pub pick: Option<Pick>,
    /// Several chosen at once, to connect, move or delete them together. Then there is no `pick`.
    pub many: Vec<String>,
    /// Only the prompt was asked for, without making anything with it.
    pub only: bool,
    pub works: HashMap<String, Work>,
    /// The models of its errands: the prompts it writes and the designs turned into Swift.
    pub engines: Vec<Engine>,
    pub notice: String,
    pub refs: Vec<super::refs::Reference>,
    /// A request waiting for its pages to be looked at.
    pub held: Option<String>,
    pub open: Option<Opened>,
    /// The design that is being tried in its place, with the state its buttons are held in.
    pub live: Option<String>,
    pub mood: String,
    pub aim: Option<Aim>,
    /// Something changed that has to be written down.
    pub dirty: bool,
    /// The user wants it without a project: opening it does not give it one.
    /// Read from disk already. Until then nothing is drawn on it, so the welcome does not flash.
    pub ready: bool,
    /// Who is working on it, with a pointer each.
    pub team: Vec<super::team::Mate>,
    /// The designs that are being written: the call of each and the piece that keeps its place.
    pub coming: Vec<(String, String)>,
    /// How much of each call has been looked at.
    pub heard: HashMap<String, usize>,
    /// What is being written over the designs, and what was done last, so that it is not drawn again.
    pub strokes: Vec<super::live::Stroke>, pub applied: std::collections::VecDeque<serde_json::Value>,
    /// Its conversation has a turn under way, and whether it changed something here.
    pub drawing: bool, pub touched: bool,
    /// The next word is for the chat: its field takes the keyboard.
    pub write: bool,
    /// The version that waits for what is still being made.
    pub due: Option<String>,
    /// The designs already looked at beside what they were asked to look like.
    pub compared: std::collections::HashSet<String>,
    /// The parts that have just been drawn, while their light lasts.
    pub births: Vec<super::glow::Birth>,
}
impl Studio {
    pub fn new(home: PathBuf, project: Option<String>) -> Studio {
        Studio { home, board: Board { project, ..Board::default() }, history: History::default(), pick: None, many: vec![], only: false, works: HashMap::new(), engines: vec![], notice: String::new(),
            refs: vec![], held: None, open: None, live: None, mood: String::new(), aim: None, dirty: false, ready: false, team: vec![], coming: vec![], heard: HashMap::new(), strokes: vec![], applied: Default::default(), drawing: false, touched: false, write: false, due: None, compared: Default::default(), births: vec![] }
    }
    /// Something connected to it already says what it is.
    pub fn fed(&self, id: &str) -> bool { self.board.sources(id).iter().any(|p| p.kind == Kind::Text && !p.prompt.is_empty()) }
    pub fn picked(&self) -> Option<&Piece> { self.pick.as_ref().and_then(|p| self.board.piece(&p.piece)) }
    pub fn busy(&self, id: &str) -> bool { self.works.get(id).is_some_and(|w| !w.bad) }

    /// Selects, or deselects. A new selection forgets the place that was waiting.
    pub fn select(&mut self, pick: Option<Pick>) {
        if self.pick == pick && self.many.is_empty() { return; }
        self.many.clear();
        if self.live.is_some() && pick.as_ref().map(|p| &p.piece) != self.live.as_ref() { self.set_live(None); }
        self.pick = pick;
    }
    /// What is chosen, one or several.
    pub fn chosen(&self) -> Vec<String> { if self.many.is_empty() { self.pick.iter().map(|p| p.piece.clone()).collect() } else { self.many.clone() } }
    pub fn choose(&mut self, mut all: Vec<String>) {
        match all.len() { 0 => self.select(None), 1 => self.select(Some(Pick::of(&all.remove(0)))), _ => { self.select(None); self.many = all; } }
    }
    /// Adds one to what is chosen, or takes it away.
    pub fn also(&mut self, id: &str) {
        let mut all = self.chosen();
        if all.iter().any(|x| x == id) { all.retain(|x| x != id) } else { all.push(id.into()) }
        self.choose(all);
    }
    pub fn set_live(&mut self, live: Option<String>) { if self.live != live { self.mood.clear(); self.live = live; } }

    // MARK: Changes

    /// Every change the user makes goes through here, so it can be undone.
    pub fn edit(&mut self, what: &str, change: impl FnOnce(&mut Board)) {
        let mut next = self.board.clone();
        change(&mut next);
        if next == self.board { return; }
        let before = std::mem::replace(&mut self.board, next);
        self.board.splice();
        self.history.note(what, before, &self.board);
        self.after();
    }
    /// What a work in progress changes by itself. It is not a step to undo.
    pub fn adjust(&mut self, change: impl FnOnce(&mut Board)) {
        let mut next = self.board.clone();
        change(&mut next);
        if next == self.board { return; }
        next.splice();
        self.board = next;
        self.after();
    }
    /// Lets go of what is no longer there and marks it to be written.
    fn after(&mut self) {
        let board = &self.board;
        if self.pick.as_ref().is_some_and(|p| board.piece(&p.piece).is_none()) { self.pick = None; }
        self.many.retain(|id| board.piece(id).is_some());
        if self.many.len() == 1 { self.pick = self.many.pop().map(|id| Pick::of(&id)); }
        if self.open.as_ref().is_some_and(|o| board.piece(&o.piece).is_none()) { self.open = None; }
        if self.live.as_ref().is_some_and(|l| board.piece(l).is_none()) { self.live = None; }
        self.board.updated = bruh_core::model::now();
        self.dirty = true;
    }
    pub fn update(&mut self, id: &str, what: Option<&str>, change: impl FnOnce(&mut Piece)) {
        // What is locked keeps its place and its size whatever the user changes in it.
        let user = what.is_some();
        let apply = |b: &mut Board| if let Some(p) = b.piece_mut(id) {
            let kept = (user && p.locked).then_some((p.x, p.y, p.w, p.h));
            change(p);
            if let Some(k) = kept { if p.locked { (p.x, p.y, p.w, p.h) = k; } }
        };
        match what { Some(what) => self.edit(what, apply), None => self.adjust(apply) }
    }
    /// Going through the history the versions of the canvas stay: they are not one of its changes.
    fn travel(&mut self, go: impl FnOnce(&mut History, &mut Board)) {
        let (marks, mark) = (std::mem::take(&mut self.board.marks), self.board.mark);
        go(&mut self.history, &mut self.board);
        (self.board.marks, self.board.mark) = (marks, mark);
        // The place that a design kept while it was being written is not something to go back to.
        let (works, coming) = (&self.works, &self.coming);
        self.board.pieces.retain(|p| p.kind != Kind::Page || !p.html.is_empty() || works.contains_key(&p.id) || coming.iter().any(|c| c.1 == p.id));
        self.after();
    }
    pub fn undo(&mut self) { if !self.history.past.is_empty() { self.travel(|h, b| { h.undo(b); }); } }
    pub fn redo(&mut self) { if !self.history.future.is_empty() { self.travel(|h, b| { h.redo(b); }); } }
    /// Goes back to how it was before that step.
    pub fn back(&mut self, i: usize) { self.travel(|h, b| h.back(i, b)); }
    /// Nothing is being made in it, and what it has is written down.
    pub fn idle(&self) -> bool { self.ready && !self.dirty && !self.drawing && self.works.values().all(|w| w.bad) }

    /// What the script of the photos puts on it. It goes on being the same canvas, of the same conversation.
    #[cfg(feature = "puppet")]
    pub fn pose(&mut self, next: Board) {
        self.stop_all();
        self.history.clear();
        self.select(None);
        self.board = Board { id: self.board.id.clone(), ..next };
        (self.aim, self.dirty, self.ready) = (Some(Aim::Fit(true)), true, true);
    }
    pub fn stop_all(&mut self) {
        let all: Vec<String> = self.works.keys().cloned().collect();
        for id in all { self.stop(&id); }
    }
    pub fn erase(&mut self, id: &str) {
        let Some((name, locked)) = self.board.piece(id).map(|p| (p.name.clone(), p.locked)) else { return };
        if locked { self.notice = t!("Está bloqueada").into(); return; }
        self.stop(id);
        self.edit(&tf!("Quitar «{name}»", name = name), |b| b.remove(id));
    }
    pub fn erase_all(&mut self, ids: &[String]) {
        let ids: Vec<&String> = ids.iter().filter(|id| self.board.piece(id).is_some_and(|p| !p.locked)).collect();
        let ids: Vec<String> = ids.into_iter().cloned().collect();
        if ids.is_empty() { self.notice = t!("Está bloqueada").into(); return; }
        for id in &ids { self.stop(id); }
        self.edit(&tf!("Quitar {n} piezas", n = ids.len()), |b| for id in &ids { b.remove(id) });
    }
    pub fn shift(&mut self, ids: &[String], dx: f64, dy: f64) { self.edit(t!("Mover"), |b| nudge(b, ids, dx, dy)); }
    /// The same while a key is held down: it goes on being the step it began.
    pub fn shift_on(&mut self, ids: &[String], dx: f64, dy: f64) { self.adjust(|b| nudge(b, ids, dx, dy)); }

    // MARK: Arranging by hand

    /// Of those, the ones the hand may move: in sight and not locked.
    pub fn loose(&self, ids: &[String]) -> Vec<String> { ids.iter().filter(|id| self.board.piece(id).is_some_and(|p| !p.locked && !p.hidden)).cloned().collect() }
    pub fn rects(&self, ids: &[String]) -> Vec<Rect> { ids.iter().filter_map(|id| self.board.piece(id)).map(|p| (p.x, p.y, p.w, p.h)).collect() }
    /// Puts each one in its box. A design whose height changes keeps the one it is given.
    pub fn reframe(&mut self, what: &str, ids: &[String], to: &[Rect]) {
        self.edit(what, |b| for (id, r) in ids.iter().zip(to) {
            let Some(p) = b.piece_mut(id).filter(|p| !p.locked) else { continue };
            if p.kind == Kind::Page && (p.h - r.3).abs() >= 1.0 { p.sized = true; }
            (p.x, p.y, p.w, p.h) = *r;
        });
    }
    fn arranged(&mut self, what: &str, place: impl Fn(&[Rect]) -> Vec<(f64, f64)>) {
        let ids = self.loose(&self.chosen());
        let was = self.rects(&ids);
        let to: Vec<Rect> = place(&was).into_iter().zip(&was).map(|((x, y), r)| (x, y, r.2, r.3)).collect();
        self.reframe(what, &ids, &to);
    }
    pub fn align(&mut self, to: Align) { self.arranged(t!("Alinear"), |all| arrange::align(all, to)); }
    pub fn distribute(&mut self, axis: Axis) { self.arranged(t!("Distribuir"), |all| arrange::distribute(all, axis)); }
    /// Up or down in the order of drawing.
    pub fn restack(&mut self, step: Step) {
        let ids = self.chosen();
        self.edit(t!("Cambiar el orden"), |b| arrange::restack(&mut b.pieces, |p| ids.contains(&p.id), step));
    }
    /// One carried to the place of another, from the list of layers.
    pub fn carry(&mut self, id: &str, onto: &str) {
        let at = |id: &str| self.board.pieces.iter().position(|p| p.id == id);
        let (Some(from), Some(to)) = (at(id), at(onto)) else { return };
        self.edit(t!("Cambiar el orden"), |b| arrange::carry(&mut b.pieces, from, to));
    }
    pub fn hide(&mut self, ids: &[String], on: bool) { self.edit(if on { t!("Ocultar") } else { t!("Mostrar") }, |b| for p in b.pieces.iter_mut().filter(|p| ids.contains(&p.id)) { p.hidden = on; }); }
    pub fn lock(&mut self, ids: &[String], on: bool) { self.edit(if on { t!("Bloquear") } else { t!("Desbloquear") }, |b| for p in b.pieces.iter_mut().filter(|p| ids.contains(&p.id)) { p.locked = on; }); }
    pub fn choose_all(&mut self) {
        let all = self.board.pieces.iter().filter(|p| !p.locked && !p.hidden).map(|p| p.id.clone()).collect();
        self.choose(all);
    }
    /// Copies of several at once, keeping how they stand to each other and what joins them: beside them, or where `shift` says.
    pub fn twin(&mut self, ids: &[String], shift: Option<(f64, f64)>) {
        if shift.is_none() && ids.len() == 1 { return self.copy(&ids[0]); }
        let pieces: Vec<Piece> = self.board.pieces.iter().filter(|p| ids.contains(&p.id)).cloned().collect();
        let wires: Vec<Wire> = self.board.links.iter().filter(|w| ids.contains(&w.to)).cloned().collect();
        let boxes: Vec<Rect> = pieces.iter().map(|p| (p.x, p.y, p.w, p.h)).collect();
        let Some(group) = arrange::bounds(&boxes) else { return };
        let delta = shift.unwrap_or_else(|| {
            // To the right until it covers nothing.
            let step = group.2 + 90.0;
            let free = (1..40).map(|n| n as f64 * step).find(|dx| !self.board.pieces.iter().any(|p| !p.hidden && arrange::touches((p.x, p.y, p.w, p.h), (group.0 + dx, group.1, group.2, group.3))));
            (free.unwrap_or(step), 0.0)
        });
        let what = tf!("Duplicar {n} piezas", n = pieces.len());
        self.graft(&what, pieces, wires, delta, " 2");
        if shift.is_none() { self.aim = Some(Aim::Pieces(self.chosen())); }
    }
    /// Puts copies of those pieces on the canvas, with new names of their own, and chooses them. One step.
    pub fn graft(&mut self, what: &str, mut pieces: Vec<Piece>, wires: Vec<Wire>, (dx, dy): (f64, f64), suffix: &str) {
        let names: HashMap<String, String> = pieces.iter().map(|p| (p.id.clone(), id())).collect();
        let new = |old: &str| names.get(old).cloned().unwrap_or_else(|| old.to_owned());
        for p in &mut pieces {
            p.id = new(&p.id);
            (p.x, p.y) = ((p.x + dx).round(), (p.y + dy).round());
            p.name += suffix;
            (p.versions, p.now, p.locked, p.hidden) = (vec![], None, false, false);
            for shot in &mut p.shots { (shot.id, shot.piece) = (id(), new(&shot.piece)); }
        }
        let all: Vec<String> = pieces.iter().map(|p| p.id.clone()).collect();
        self.edit(what, |b| {
            b.pieces.extend(pieces);
            for w in wires {
                let w = Wire { from: new(&w.from), to: new(&w.to), ..w };
                if b.allows(&w.from, &w.to) { b.links.push(w); }
            }
        });
        self.choose(all);
    }
    /// A new piece with all of those connected to it, at their right.
    pub fn join(&mut self, kind: Kind, ids: &[String]) {
        let from: Vec<&Piece> = ids.iter().filter_map(|id| self.board.piece(id)).filter(|p| feeds(p.kind, kind)).collect();
        let Some(first) = from.first() else { self.notice = t!("Esas dos piezas no se pueden conectar").into(); return };
        let mut piece = Piece::new(kind, bruh_lang::tr(kind.named()), 0.0, 0.0, 0.0, 0.0);
        piece.shape(match kind { Kind::Video | Kind::Film => "16:9", Kind::Character => "4:3", _ => "1:1" });
        if kind == Kind::Film { let ratio = first.ratio.clone(); piece.shape(&ratio); }
        // Beside the one that is most to the right, at the middle of all of them.
        let last = from.iter().max_by(|a, b| (a.x + a.w).total_cmp(&(b.x + b.w))).map(|p| p.id.clone());
        let (top, end) = from.iter().fold((f64::MAX, f64::MIN), |(t, e), p| (t.min(p.y), e.max(p.y + p.h)));
        let ids: Vec<String> = from.iter().map(|p| p.id.clone()).collect();
        let (x, y) = self.board.place(piece.w, piece.h, last.as_deref(), true);
        let middle = ((top + end - piece.h) / 2.0).round();
        let free = !self.board.pieces.iter().any(|p| p.x < x + piece.w && p.x + p.w > x && p.y < middle + piece.h + 40.0 && p.y + p.h + 40.0 > middle);
        (piece.x, piece.y) = (x.round(), if free { middle } else { y.round() });
        let new = piece.id.clone();
        self.edit(&tf!("Añadir {what}", what = bruh_lang::tr(kind.named()).to_lowercase()), |b| {
            b.pieces.push(piece);
            for f in &ids { if b.allows(f, &new) { b.links.push(Wire::of(f, &new)); } }
        });
        self.select(Some(Pick::of(&new)));
        self.aim = Some(Aim::Pieces(ids.into_iter().chain([new]).collect()));
    }
    pub fn copy(&mut self, of: &str) {
        let Some(mut twin) = self.board.piece(of).cloned() else { return };
        let name = twin.name.clone();
        let spot = self.board.place(twin.w, twin.h, Some(of), false);
        twin.id = id(); (twin.x, twin.y) = spot; twin.name += " 2"; twin.versions = vec![]; twin.now = None; (twin.locked, twin.hidden) = (false, false);
        let new = twin.id.clone();
        self.edit(&tf!("Duplicar «{name}»", name = name), |b| {
            b.pieces.push(twin);
            let extra: Vec<Wire> = b.links.iter().filter(|w| w.to == of).map(|w| Wire { to: new.clone(), ..w.clone() }).collect();
            b.links.extend(extra);
        });
        self.select(Some(Pick::of(&new)));
        self.aim = Some(Aim::Piece(new));
    }
    pub fn link(&mut self, from: &str, to: &str) {
        if !self.board.allows(from, to) { self.notice = t!("Esas dos piezas no se pueden conectar").into(); return; }
        self.edit(t!("Conectar"), |b| b.links.push(Wire::of(from, to)));
    }
    /// The empty place of a design, drawn by hand: what it is going to be is said in the chat, which takes it along.
    pub fn frame(&mut self, x: f64, y: f64, w: f64, h: f64) {
        let piece = Piece::new(Kind::Page, bruh_lang::tr(Kind::Page.named()), x.round(), y.round(), w.round(), h.round());
        let new = piece.id.clone();
        self.edit(&tf!("Añadir {what}", what = bruh_lang::tr(Kind::Page.named()).to_lowercase()), |b| b.pieces.push(piece));
        self.select(Some(Pick::of(&new)));
        self.write = true;
    }
    /// Adds an empty piece.
    pub fn add(&mut self, kind: Kind, format: Format, at: Option<(f64, f64)>, from: Option<&str>) {
        let (w, h) = format.size();
        let mut piece = Piece::new(kind, bruh_lang::tr(kind.named()), 0.0, 0.0, w, h);
        if kind == Kind::Text { (piece.w, piece.h) = (320.0, 180.0); } else if kind != Kind::Page { piece.shape(match kind { Kind::Video | Kind::Film => "16:9", Kind::Character => "4:3", _ => "1:1" }); }
        let before = from.and_then(|f| self.board.piece(f));
        if kind == Kind::Video { if let Some(b) = before.filter(|b| b.kind == Kind::Video) { let (ratio, quality) = (b.ratio.clone(), b.quality.clone()); piece.shape(&ratio); piece.quality = quality; } }
        // A film takes the whole row of clips that comes to this one.
        let clips: Vec<String> = match from { Some(f) if kind == Kind::Film => self.board.chain(f), Some(f) => vec![f.into()], None => vec![] };
        if kind == Kind::Film { if let Some(ratio) = clips.first().and_then(|c| self.board.piece(c)).map(|p| p.ratio.clone()) { piece.shape(&ratio); } }
        let near = from.map(str::to_owned).or_else(|| self.pick.as_ref().map(|p| p.piece.clone()));
        let place = match at {
            Some((x, y)) => (x, y - if from.is_none() { 0.0 } else { (piece.h / 2.0).min(300.0) }),
            None => self.board.place(piece.w, piece.h, near.as_deref(), from.is_some()),
        };
        (piece.x, piece.y) = (place.0.round(), place.1.round());
        let new = piece.id.clone();
        self.edit(&tf!("Añadir {what}", what = bruh_lang::tr(kind.named()).to_lowercase()), |b| {
            b.pieces.push(piece);
            for f in &clips { if b.allows(f, &new) { b.links.push(Wire::of(f, &new)); } }
        });
        self.select(Some(Pick::of(&new)));
        self.aim = Some(Aim::Piece(new));
        self.write = kind == Kind::Page;
    }
    pub fn insert(&mut self, html: String, name: &str, format: Format, engine: Option<&Engine>, quiet: bool, place: Option<Piece>) -> String {
        let (w, h) = format.size();
        let mut piece = Piece::new(Kind::Page, name, 0.0, 0.0, w, h);
        piece.html = html; piece.client = engine.map(|e| e.client); piece.model = engine.map(|e| e.model.clone());
        (piece.x, piece.y) = self.board.place(w, h, None, false);
        // The one that kept its place gives it its name too: whoever was looking at it goes on.
        if let Some(kept) = place { (piece.id, piece.x, piece.y, piece.h) = (kept.id, kept.x, kept.y, kept.h); }
        let new = piece.id.clone();
        self.edit(&tf!("Añadir «{name}»", name = name), |b| b.pieces.push(piece));
        if !quiet { self.select(Some(Pick::of(&new))); self.aim = Some(Aim::Piece(new.clone())); }
        new
    }
    /// Gives a piece the shape of its file.
    pub fn sized(piece: &mut Piece, width: f64, height: f64) {
        let keep = piece.ratio.clone();
        piece.shape(&format!("{}:{}", width as i64, height as i64));
        piece.ratio = design::RATIOS.iter().find(|r| **r == keep).map_or(keep, |r| r.to_string());
    }

    /// Changes some of the source by hand.
    pub fn by_hand(&mut self, id: &str, ops: &[bruh_core::board::layers::Op]) -> Result<(), String> {
        let Some(p) = self.board.piece(id) else { return Ok(()) };
        if p.locked || self.busy(id) { return Err(t!("Ahora no se puede cambiar: está bloqueado o se está dibujando").into()); }
        let html = bruh_core::board::layers::edit(&p.html, ops)?;
        self.rewrite(id, t!("Editar a mano"), html);
        Ok(())
    }
    /// One version holds everything that is changed by hand in a row, so the list is not one line for each point of a margin; each
    /// change is still a step to undo.
    pub fn rewrite(&mut self, id: &str, what: &str, html: String) {
        self.update(id, Some(what), |p| {
            if p.html == html { return; }
            let on = p.versions.iter().any(|v| v.n == p.number() && v.said == BY_HAND);
            let change = |p: &mut Piece| (p.html, p.swift) = (html, None);
            if on { change(p) } else { p.renew(BY_HAND, change) }
        });
    }

    // MARK: Versions

    pub fn show(&mut self, id: &str, n: u32) {
        let Some(name) = self.board.piece(id).map(|p| p.name.clone()) else { return };
        self.update(id, Some(&tf!("Volver a la v{n} de «{name}»", n = n, name = name)), |p| p.show(n));
    }
    /// Puts versions beside or under the piece, as pieces of their own, to compare them.
    pub fn spread(&mut self, of: &str, numbers: &[u32], below: bool) {
        let Some(piece) = self.board.piece(of).cloned() else { return };
        if piece.versions.is_empty() || numbers.is_empty() { return; }
        let mut made: Vec<String> = vec![];
        let what = if numbers.len() == 1 { tf!("Sacar la v{n}", n = numbers[0]) } else { t!("Comparar versiones").into() };
        self.edit(&what, |b| {
            for n in numbers {
                let Some(old) = piece.versions.iter().find(|v| v.n == *n) else { continue };
                let mut twin = piece.clone();
                twin.id = id(); twin.versions = vec![]; twin.now = None; twin.name = format!("{} · v{n}", piece.name);
                twin.wear(old);
                // The first one goes under it, and the others follow in the same row.
                (twin.x, twin.y) = if below && made.is_empty() { b.under(of, twin.w, twin.h) } else { b.place(twin.w, twin.h, Some(made.last().map_or(of, String::as_str)), false) };
                made.push(twin.id.clone());
                b.pieces.push(twin);
            }
        });
        let Some(first) = made.first().cloned() else { return };
        if made.len() == 1 { self.select(Some(Pick::of(&first))); self.aim = Some(Aim::Piece(first)); }
        else { self.select(None); made.insert(0, of.into()); self.aim = Some(Aim::Pieces(made)); }
    }

    // MARK: Screens that lead to others

    pub fn hop(&self, pick: &Pick) -> Option<&Hop> { self.board.hops.iter().find(|h| h.from == pick.piece && h.name == pick.name && h.path.is_none() == pick.n.is_none()) }
    pub fn lead(&mut self, pick: &Pick, to: &str, path: Option<String>) {
        let Some(name) = self.board.piece(to).map(|p| p.name.clone()) else { return };
        let pick = pick.clone();
        self.edit(&tf!("Enlazar con «{name}»", name = name), |b| {
            if let Some(hop) = b.hops.iter_mut().find(|h| h.from == pick.piece && h.path == path) { hop.to = to.into(); hop.name = pick.name; }
            else { b.hops.push(Hop { id: id(), from: pick.piece, path, name: pick.name, to: to.into(), ..Hop::default() }); }
        });
    }
    pub fn change_hop(&mut self, hop: &str, what: impl FnOnce(&mut Hop)) { self.edit(t!("Cambiar el enlace"), |b| if let Some(h) = b.hops.iter_mut().find(|h| h.id == hop) { what(h) }); }
    pub fn cut_hop(&mut self, hop: &str) { self.edit(t!("Quitar el enlace"), |b| b.hops.retain(|h| h.id != hop)); }
    /// The design where a prototype begins, or the one selected.
    pub fn first_page(&self) -> Option<String> {
        let pages: Vec<&Piece> = self.board.pieces.iter().filter(|p| p.kind == Kind::Page && !p.html.is_empty() && !p.hidden).collect();
        let from = |id: &str| self.board.hops.iter().any(|h| h.from == id);
        let to = |id: &str| self.board.hops.iter().any(|h| h.to == id);
        pages.iter().find(|p| self.pick.as_ref().is_some_and(|k| k.piece == p.id)).or_else(|| pages.iter().find(|p| from(&p.id) && !to(&p.id))).or_else(|| pages.iter().find(|p| from(&p.id))).or_else(|| pages.first()).map(|p| p.id.clone())
    }
    pub fn enter(&mut self, id: &str) {
        if self.board.piece(id).is_none_or(Piece::empty) { return; }
        self.set_live(None);
        self.open = Some(Opened { piece: id.into(), code: false });
    }
    /// The canvas is closed. What is being made goes on.
    pub fn stop_looking(&mut self) { self.many.clear(); (self.open, self.live, self.pick) = (None, None, None); }
    /// Escape, or the arrow: what is open closes, then the try, the place and the selection. `false` when there was nothing left.
    pub fn leave(&mut self) -> bool {
        if self.open.take().is_some() { return true; }
        if self.live.is_some() { self.set_live(None); return true; }
        if self.pick.is_some() || !self.many.is_empty() { self.select(None); return true; }
        false
    }

    // MARK: Video

    pub fn summary(piece: &Piece) -> String { if piece.shots.len() == 1 { t!("1 clip").into() } else { tf!("{n} clips", n = piece.shots.len()) } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bruh_core::board::make;
    fn studio() -> Studio { let mut s = Studio::new(PathBuf::from("/nowhere"), None); s.ready = true; s }
    #[test]
    fn a_design_begins_as_an_empty_place_and_is_said_in_the_chat() {
        let mut s = studio();
        s.add(Kind::Page, Format::Phone, None, None);
        assert!(s.board.pieces.len() == 1 && s.board.pieces[0].html.is_empty() && s.write && s.pick.is_some());
        s.add(Kind::Image, Format::Page, None, None);
        assert_eq!((s.board.pieces.len(), s.pick.is_some(), s.write), (2, true, false));
        assert!(s.leave() && !s.leave());
        s.undo(); s.undo();
        assert!(s.board.pieces.is_empty() && s.pick.is_none());
    }
    #[test]
    fn what_is_changed_by_hand_is_one_version_and_many_steps() {
        use bruh_core::board::layers::Op;
        let mut s = studio();
        let id = s.insert("<!doctype html><html><head></head><body><h1 id=\"a\">Hola</h1></body></html>".into(), "Inicio", Format::Page, None, true, None);
        let steps = s.history.past.len();
        for words in ["Buenas", "Adiós"] { s.by_hand(&id, &[Op::SetText { layer: "a".into(), text: words.into() }]).unwrap(); }
        let p = s.board.piece(&id).unwrap();
        assert!(p.html.contains(">Adiós<"));
        assert_eq!((p.versions.len(), s.history.past.len() - steps), (2, 2));
        s.undo();
        assert!(s.board.piece(&id).unwrap().html.contains(">Buenas<"));
        s.lock(&[id.clone()], true);
        assert!(s.by_hand(&id, &[Op::SetText { layer: "a".into(), text: "No".into() }]).is_err());
    }
    #[test]
    fn several_are_joined_in_one_that_is_made_with_all_of_them() {
        let mut s = studio();
        for _ in 0..2 { s.add(Kind::Character, Format::Page, None, None); }
        let ids: Vec<String> = s.board.pieces.iter().map(|p| p.id.clone()).collect();
        s.choose(ids.clone());
        assert!(s.pick.is_none() && s.many.len() == 2);
        s.join(Kind::Video, &ids);
        let video = s.board.pieces[2].clone();
        assert_eq!((s.board.links.len(), s.many.len(), s.pick.as_ref().map(|p| p.piece.clone())), (2, 0, Some(video.id.clone())));
        assert_eq!(make::start(&make::cast(&s.board, &video.id)), "Con «Personaje» y «Personaje 2»");
        // Nothing is covered by it.
        assert!(s.board.pieces[..2].iter().all(|p| p.x + p.w <= video.x));
        s.undo();
        s.choose(ids.clone());
        s.also(&ids[0]);
        assert!(s.many.is_empty() && s.pick.as_ref().unwrap().piece == ids[1]);
        s.also(&ids[0]);
        s.erase_all(&s.chosen());
        assert!(s.board.pieces.is_empty() && s.many.is_empty());
    }
    #[test]
    fn what_is_locked_stays_and_several_are_copied_in_one_step() {
        let mut s = studio();
        s.add(Kind::Image, Format::Page, None, None);
        let image = s.board.pieces[0].id.clone();
        s.add(Kind::Video, Format::Page, None, Some(&image));
        let video = s.board.pieces[1].id.clone();
        s.lock(std::slice::from_ref(&image), true);
        let was = (s.board.pieces[0].x, s.board.pieces[0].w);
        s.shift(&[image.clone(), video.clone()], 10.0, 0.0);
        s.update(&image, Some("x"), |p| p.shape("16:9"));
        s.erase(&image);
        assert_eq!((s.board.pieces.len(), s.board.pieces[0].x, s.board.pieces[0].w), (2, was.0, was.1));
        s.choose_all();
        assert_eq!(s.chosen(), vec![video.clone()]);
        let steps = s.history.past.len();
        s.twin(&[image.clone(), video.clone()], None);
        assert_eq!((s.board.pieces.len(), s.board.links.len(), s.history.past.len(), s.chosen().len()), (4, 2, steps + 1, 2));
        assert!(!s.board.pieces[2].locked && s.board.links[1].from == s.board.pieces[2].id);
        s.undo();
        assert_eq!(s.board.pieces.len(), 2);
    }
    #[test]
    fn going_back_keeps_the_versions_of_the_canvas() {
        let mut s = studio();
        s.add(Kind::Image, Format::Page, None, None);
        s.adjust(|b| { b.marks.push(bruh_core::board::marks::Mark { n: 1, ..Default::default() }); b.mark = Some(1); });
        s.undo();
        assert_eq!((s.board.pieces.len(), s.board.marks.len(), s.board.mark), (0, 1, Some(1)));
        s.redo();
        assert_eq!((s.board.pieces.len(), s.board.marks.len()), (1, 1));
    }
    #[test]
    fn copies_keep_what_feeds_them_and_links_say_no_when_they_cannot() {
        let mut s = studio();
        s.add(Kind::Image, Format::Page, None, None);
        let image = s.board.pieces[0].id.clone();
        s.add(Kind::Video, Format::Page, None, Some(&image));
        let video = s.board.pieces[1].id.clone();
        assert_eq!((s.board.links.len(), make::start(&make::cast(&s.board, &video)).as_str()), (1, "Empieza en «Imagen»"));
        s.copy(&video);
        assert_eq!((s.board.pieces[2].name.as_str(), s.board.links.len()), ("Vídeo 2", 2));
        s.link(&video, &image);
        assert_eq!(s.notice, "Esas dos piezas no se pueden conectar");
    }
}
