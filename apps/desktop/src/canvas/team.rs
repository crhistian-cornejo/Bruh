//! Who is working on the canvas, each with a pointer that carries its name: the design, the pictures, the texts… They go to the part
//! they change as they change it, from what the models are writing (`Live.sketches`), what they ask for and what is being made.
use super::{camera::View, studio::{Studio, Work}, *};
use crate::{feel::{Moving, spring}, room::Room};
use bruh_core::{board::{Kind, Piece, layers}, desk::Status};
use serde_json::Value;
use std::{collections::VecDeque, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Craft { Design, Images, Video, Motion, Writing, Identity, Notes, Research }
impl Craft {
    pub const KEYS: [&str; 8] = ["design", "images", "video", "motion", "writing", "identity", "notes", "research"];
    const ALL: [Craft; 8] = [Craft::Design, Craft::Images, Craft::Video, Craft::Motion, Craft::Writing, Craft::Identity, Craft::Notes, Craft::Research];
    pub fn of(key: &str) -> Option<Craft> { Self::KEYS.iter().position(|k| *k == key).map(|i| Self::ALL[i]) }
    pub fn name(self) -> &'static str {
        match self { Craft::Design => t!("Diseño"), Craft::Images => t!("Imágenes"), Craft::Video => t!("Vídeo"), Craft::Motion => t!("Animación"), Craft::Writing => t!("Textos"), Craft::Identity => t!("Identidad"), Craft::Notes => t!("Notas"), Craft::Research => t!("Investigación") }
    }
    /// Dark enough for white words over it.
    fn ink(self) -> Hsla {
        rgb(match self { Craft::Design => 0x6d4aff, Craft::Images => 0xc2410c, Craft::Video => 0xc92a5c, Craft::Motion => 0x087f5b, Craft::Writing => 0x1769b8, Craft::Identity => 0x9c36b5, Craft::Notes => 0x946200, Craft::Research => 0x4f6272 }).into()
    }
    /// Who does it when nobody said.
    pub fn guess(tool: &str, input: &Value) -> Craft {
        if let Some(said) = input["by"].as_str().and_then(Craft::of) { return said; }
        match (tool, input["kind"].as_str()) {
            ("add_media", Some("video")) => return Craft::Video,
            ("add_media", Some("text")) => return Craft::Notes,
            ("add_media", _) => return Craft::Images,
            _ => {}
        }
        let ops: Vec<&str> = input["operations"].as_array().into_iter().flatten().filter_map(|o| o["op"].as_str()).collect();
        if !ops.is_empty() && ops.iter().all(|o| *o == "set_text") { Craft::Writing } else if !ops.is_empty() && ops.iter().all(|o| *o == "set_variables") { Craft::Identity } else { Craft::Design }
    }
    fn makes(kind: Kind) -> Craft { match kind { Kind::Image | Kind::Character => Craft::Images, Kind::Video | Kind::Film => Craft::Video, Kind::Text => Craft::Notes, Kind::Page => Craft::Design } }
}

/// The most boxes one goes by for each picture, how long it is in each, and how long they take to go out.
const HOPS: usize = 6;
const HOP: Duration = Duration::from_millis(28);
const FADE: f32 = 0.42;
/// One that has had nothing to do for this long leaves the canvas to the others.
const IDLE: Duration = Duration::from_millis(2500);

/// One of them. What is being made has its own, tied to its piece.
pub struct Mate {
    pub craft: Craft, work: Option<String>, piece: String, layer: Option<usize>, x: Moving, y: Moving, light: Moving, placed: bool,
    /// The last time it had something to do, and the elements it has still to go by.
    at: Instant, trail: VecDeque<usize>, hop: Instant,
    /// The boxes it has just drawn, which go out behind it.
    boxes: Vec<(usize, Instant)>,
}
impl Mate { 
    /// Whether it draws in that design, and how much it is seen.
    pub fn draws(&self, piece: &str) -> bool { self.work.is_none() && self.piece == piece }
    pub fn shine(&self) -> f32 { self.light.value().clamp(0.0, 1.0) }
    fn new(craft: Craft, work: Option<String>, piece: &str) -> Mate { Mate { craft, work, piece: piece.into(), layer: None, x: Moving::new(0.0), y: Moving::new(0.0), light: Moving::new(0.0), placed: false, at: Instant::now(), trail: VecDeque::new(), hop: Instant::now(), boxes: vec![] } } }

impl Studio {
    /// Sends one to a piece, or to a part of it.
    pub fn point(&mut self, craft: Craft, piece: &str, layer: Option<usize>) {
        match self.team.iter_mut().find(|m| m.work.is_none() && m.craft == craft) {
            Some(m) => {
                m.at = Instant::now();
                if m.piece != piece { (m.trail, m.boxes) = (VecDeque::new(), vec![]); }
                if m.piece != piece || layer.is_some() { (m.piece, m.layer) = (piece.into(), layer); }
                if m.placed && m.light.goal() < 1.0 { m.light.to(1.0, crate::feel::smooth(0.16)); }
            }
            None => { let mut m = Mate::new(craft, None, piece); m.layer = layer; self.team.push(m); }
        }
    }
    /// The layers that an edit names, the last one it got to.
    pub fn point_edit(&mut self, craft: Craft, id: &str, input: &Value) {
        let Some(html) = self.board.piece(id).map(|p| p.html.clone()) else { return };
        let layer = input["operations"].as_array().into_iter().flatten().rev().find_map(|op| layers::number(&html, op["layer"].as_str()?)).map(|n| n.0);
        self.point(craft, id, layer);
    }
    /// What has just been drawn in a design: who was at it goes by all of it, quickly.
    pub fn drew(&mut self, piece: &str, fresh: &[usize]) {
        if fresh.is_empty() { return; }
        let Some(m) = self.team.iter_mut().filter(|m| m.work.is_none() && m.piece == piece).max_by_key(|m| m.at) else { return };
        // Of many, some spread among them, and always the last.
        let every = fresh.len().div_ceil(HOPS);
        m.trail = fresh.iter().rev().step_by(every).rev().copied().collect();
        m.at = Instant::now();
    }
    /// The place a design being written already took, for the whole one to be put in.
    pub fn claim(&mut self) -> Option<Piece> {
        let at = self.coming.iter().position(|c| self.board.piece(&c.1).is_some())?;
        let id = self.coming.remove(at).1;
        let piece = self.board.piece(&id).cloned();
        self.adjust(|b| b.remove(&id));
        piece
    }
}

/// The turn that began or ended, and what is being written now. Called each time the desk has news.
pub fn follow(room: &mut Room, cx: &mut Context<Room>) {
    let known: Vec<(String, String)> = {
        let state = &room.parts.canvas;
        let boards: Vec<&str> = state.studio.iter().chain(&state.parked).map(|s| s.board.id.as_str()).collect();
        if boards.is_empty() { return; }
        room.desk.read(|s| s.chats.iter().filter_map(|c| { let k = c.canvas.as_ref()?; boards.contains(&k.board.as_str()).then(|| (c.id.clone(), k.board.clone())) }).collect())
    };
    for (chat, board) in known {
        let (live, sketches, said) = room.desk.read(|s| (matches!(s.status(&chat), Status::Working | Status::Waiting), s.live.get(&chat).map(|l| l.sketches.clone()).unwrap_or_default(),
            s.chat(&chat).and_then(|c| c.items.iter().rev().find(|i| i.mine && !i.auto)).map(|i| i.text.clone()).unwrap_or_default()));
        on(room, &board, cx, |room, cx| {
            let Some(was) = room.parts.canvas.studio.as_ref().map(|s| s.drawing) else { return };
            if live && !was {
                // What the user changed by hand since the last one is a version of its own.
                super::marks::cut(room, t!("Tus cambios").into(), cx);
                if let Some(s) = &mut room.parts.canvas.studio { s.drawing = true; s.touched = false; }
            }
            if live { live::sketch(room, &sketches, cx); }
            if !live && was {
                if let Some(s) = &mut room.parts.canvas.studio {
                    s.drawing = false;
                    (s.strokes, s.applied) = (vec![], Default::default());
                    // What was left half written goes away.
                    let left: Vec<String> = std::mem::take(&mut s.coming).into_iter().map(|c| c.1).filter(|id| s.board.piece(id).is_some_and(|p| p.html.is_empty())).collect();
                    if !left.is_empty() { s.adjust(|b| for id in &left { b.remove(id) }); }
                    for m in s.team.iter_mut().filter(|m| m.work.is_none()) { m.light.to(0.0, crate::feel::smooth(1.1)); }
                    if std::mem::take(&mut s.touched) { s.due = Some(shown(&said)); }
                }
                room.parts.canvas.ui.shots.playing.clear();
                room.parts.canvas.ui.shots.drafts.retain(|id, _| room.parts.canvas.studio.as_ref().is_some_and(|s| s.busy(id)));
                cx.notify();
            }
        });
    }
}
/// The message as its version is called: its first words, without what went with it.
fn shown(said: &str) -> String {
    let words = bruh_core::board::say::without(said).map_or_else(|| said.to_owned(), |(_, words)| words);
    let first = bruh_core::titles::short(words.lines().find(|l| !l.trim().is_empty()).unwrap_or_default());
    if first.is_empty() { t!("Cambios de Bruh").into() } else { first }
}

/// The pointers over the pieces.
pub fn draw(room: &mut Room, view: View, size: (f32, f32), window: &mut Window, cx: &mut Context<Room>) -> Vec<AnyElement> {
    let still = cx.reduce_motion();
    let state = &mut room.parts.canvas;
    let Some(s) = &mut state.studio else { return vec![] };
    // What is being made has whoever makes it beside it.
    let busy = |w: &Work| !w.bad;
    for (id, _) in s.works.iter().filter(|(_, w)| busy(w)) {
        if s.team.iter().any(|m| m.work.as_ref() == Some(id)) { continue; }
        if let Some(p) = s.board.piece(id) { s.team.push(Mate::new(Craft::makes(p.kind), Some(id.clone()), id)); }
    }
    let (works, board, shots) = (&s.works, &s.board, &state.ui.shots);
    let (mut moving, now) = (false, Instant::now());
    let last = s.team.iter().map(|m| m.at).max();
    let mut wake: Option<Duration> = None;
    s.team.retain_mut(|m| {
        let Some(p) = board.piece(&m.piece).filter(|p| !p.hidden) else { return false };
        if m.work.as_ref().is_some_and(|id| !works.get(id).is_some_and(busy)) { m.work = None; m.light.to(0.0, crate::feel::smooth(1.1)); }
        // The one that wrote last stays while the turn goes on: it is who is thinking.
        if m.work.is_none() && Some(m.at) != last && m.light.goal() > 0.0 {
            match IDLE.checked_sub(m.at.elapsed()) { Some(left) => wake = Some(wake.map_or(left, |w| w.min(left))), None => m.light.to(0.0, crate::feel::smooth(0.5)) }
        }
        m.boxes.retain(|b| b.1.elapsed().as_secs_f32() < FADE);
        if still { if let Some(n) = m.trail.pop_back() { m.layer = Some(n); m.trail.clear(); } }
        else if !m.trail.is_empty() && now >= m.hop {
            let n = m.trail.pop_front();
            m.boxes.extend(n.map(|n| (n, now)));
            (m.layer, m.hop) = (n, now + HOP);
        }
        moving |= !m.trail.is_empty() || !m.boxes.is_empty();
        // To the part it is at; with none, inside the piece, a little lower as it is written.
        let part = m.layer.and_then(|n| shots.element(&p.id, n));
        let (x, y) = match part { Some(e) => (p.x + e.x + (e.w * 0.62).min(e.w - 6.0), p.y + e.y + (e.h * 0.55).min(420.0)), None => { let low = shots.last(&p.id).map_or(p.h * 0.45, |e| (e.y + e.h * 0.5).min(p.h - 30.0)); (p.x + p.w * 0.58, p.y + low) } };
        let (x, y) = (x as f32, y as f32);
        if !m.placed || still { m.x.jump(x); m.y.jump(y); m.placed = true; if still { m.light.jump(if m.light.goal() > 0.0 || !m.light.moving() && m.light.value() == 0.0 { 1.0 } else { 0.0 }) } else { m.light.to(1.0, crate::feel::smooth(0.25)); } }
        if m.x.goal() != x { m.x.to(x, spring(0.2, 0.08)); }
        if m.y.goal() != y { m.y.to(y, spring(0.2, 0.04)); }
        moving |= m.x.moving() || m.y.moving() || m.light.moving();
        m.light.goal() > 0.0 || m.light.moving()
    });
    if moving { window.request_animation_frame(); }
    if let Some(left) = wake { cx.spawn(async move |this, cx| { cx.background_executor().timer(left).await; let _ = this.update(cx, |_, cx| cx.notify()); }).detach(); }
    // The boxes of what it draws, in its colour: the one it is at with its name, and the ones before going out.
    let mut all: Vec<AnyElement> = vec![];
    for m in s.team.iter().filter(|m| m.work.is_none() && !still) {
        let Some(p) = board.piece(&m.piece) else { continue };
        for (n, at) in m.boxes.iter().filter(|b| s.newness(&p.id, b.0) == 0.0) {
            let Some(e) = shots.element(&p.id, *n) else { continue };
            let light = (1.0 - at.elapsed().as_secs_f32() / FADE).clamp(0.0, 1.0) * m.light.value().clamp(0.0, 1.0);
            let (x, y) = view.screen(p.x + e.x, p.y + e.y);
            all.push(outline((x, y, e.w as f32 * view.z, e.h as f32 * view.z), &e.tag, m.craft.ink(), light, Some(*n) == m.layer));
        }
    }
    // Two on the same spot stand one under the other.
    let mut taken: Vec<(f32, f32)> = vec![];
    all.extend(s.team.iter().filter_map(|m| {
        let (x, mut y) = view.screen(m.x.value() as f64, m.y.value() as f64);
        while taken.iter().any(|t| (t.0 - x).abs() < 90.0 && (t.1 - y).abs() < 27.0) { y += 28.0; }
        taken.push((x, y));
        (x > -140.0 && y > -40.0 && x < size.0 + 10.0 && y < size.1 + 10.0).then(|| pointer(m.craft, x, y, m.light.value().clamp(0.0, 1.0)))
    }));
    all
}
/// An element as it is drawn: its box, and what it is.
fn outline((x, y, w, h): (f32, f32, f32, f32), tag: &str, ink: Hsla, light: f32, named: bool) -> AnyElement {
    div().absolute().left(px(x - 1.0)).top(px(y - 1.0)).w(px(w + 2.0)).h(px(h + 2.0)).rounded(px(2.0)).border(px(1.5)).border_color(ink.opacity(light)).bg(ink.opacity(0.07 * light))
        .when(named && w > 40.0, |d| d.child(div().absolute().left(px(-1.5)).top(px(-16.0)).h(px(15.0)).px(px(5.0)).rounded_t(px(3.0)).bg(ink.opacity(light)).text_color(white().opacity(light)).text_size(px(10.0)).line_height(px(15.0)).font_weight(FontWeight::MEDIUM).child(tag.to_owned())))
        .into_any_element()
}
/// An arrow with its name under it, the same size however far the canvas is seen from.
fn pointer(craft: Craft, x: f32, y: f32, light: f32) -> AnyElement {
    let ink = craft.ink();
    let arrow = canvas(|_, _, _| {}, move |b, _, window, _| {
        let at = |x: f32, y: f32| b.origin + point(px(x), px(y));
        let shape = |mut path: PathBuilder| {
            path.move_to(at(1.5, 1.5)); path.line_to(at(15.5, 7.2)); path.line_to(at(9.0, 9.2)); path.line_to(at(6.6, 15.6)); path.close();
            path.build().ok()
        };
        if let Some(path) = shape(PathBuilder::stroke(px(2.6))) { window.paint_path(path, white().opacity(light)); }
        if let Some(path) = shape(PathBuilder::fill()) { window.paint_path(path, ink.opacity(light)); }
    }).absolute().left_0().top_0().size(px(18.0));
    div().absolute().left(px(x)).top(px(y)).opacity(light).child(arrow)
        .child(div().absolute().left(px(12.0)).top(px(14.0)).h(px(21.0)).px(px(8.0)).flex().items_center().rounded(crate::look::corner::SMALL).bg(ink).text_color(white()).text_size(px(11.0)).font_weight(FontWeight::SEMIBOLD).whitespace_nowrap()
            .shadow(vec![BoxShadow { color: black().opacity(0.16), offset: point(px(0.0), px(2.0)), blur_radius: px(6.0), spread_radius: px(0.0), inset: false }]).child(craft.name()))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    // One by one: gpui brings a `test` of its own.
    use super::{Craft, Kind, Piece, Studio, Value};
    use gpui::Rgba;
    use serde_json::json;
    #[test]
    fn each_part_has_who_does_it() {
        assert!(Craft::KEYS.iter().all(|k| Craft::of(k).is_some()) && Craft::of("otro").is_none());
        let guess = |tool: &str, input: Value| Craft::guess(tool, &input);
        assert_eq!(guess("edit_design", json!({"by": "motion", "operations": [{"op": "set_text"}]})), Craft::Motion);
        assert_eq!(guess("edit_design", json!({"operations": [{"op": "set_text"}, {"op": "set_text"}]})), Craft::Writing);
        assert_eq!(guess("edit_design", json!({"operations": [{"op": "set_variables"}]})), Craft::Identity);
        assert_eq!(guess("edit_design", json!({"operations": [{"op": "set_text"}, {"op": "insert"}]})), Craft::Design);
        assert_eq!((guess("add_media", json!({"kind": "video"})), guess("add_media", json!({"kind": "image"})), guess("add_design", json!({}))), (Craft::Video, Craft::Images, Craft::Design));
    }
    #[test]
    fn white_words_are_read_over_every_colour() {
        for craft in Craft::ALL {
            let c: Rgba = craft.ink().into();
            let l = |v: f32| if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
            let lum = 0.2126 * l(c.r) + 0.7152 * l(c.g) + 0.0722 * l(c.b);
            assert!(1.05 / (lum + 0.05) >= 4.5, "{craft:?}");
        }
    }
    #[test]
    fn one_goes_from_piece_to_piece_and_the_place_of_a_design_is_kept_for_it() {
        let mut s = Studio::new("/nowhere".into(), None);
        s.ready = true;
        s.point(Craft::Design, "a", None);
        s.point(Craft::Writing, "a", Some(3));
        s.point(Craft::Design, "b", Some(1));
        assert_eq!(s.team.iter().map(|m| (m.craft, m.piece.as_str(), m.layer)).collect::<Vec<_>>(), [(Craft::Design, "b", Some(1)), (Craft::Writing, "a", Some(3))]);
        let p = Piece::new(Kind::Page, "A", 40.0, 7.0, 100.0, 100.0);
        s.coming.push(("t".into(), p.id.clone()));
        s.adjust(|b| b.pieces.push(p));
        assert_eq!(s.claim().map(|p| p.x), Some(40.0));
        assert!(s.board.pieces.is_empty() && s.history.past.is_empty() && s.claim().is_none());
    }
}
