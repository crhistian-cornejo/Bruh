//! The canvas: its pieces, how they feed each other and where a new one goes (`Sources/Canvas/Board.swift`). It draws nothing.
pub mod arrange;
pub mod art;
pub mod design;
pub mod fill;
pub mod film;
pub mod history;
pub mod layers;
pub mod make;
pub mod marks;
pub mod say;
pub mod store;

use crate::model::{Client, id, now};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Kind { #[default] Page, Image, Video, Character, Text, Film }
impl Kind {
    /// The name of a new one, as Swift gives it.
    pub fn named(self) -> &'static str { match self { Kind::Page => t!("Diseño"), Kind::Image => t!("Imagen"), Kind::Video => t!("Vídeo"), Kind::Character => t!("Personaje"), Kind::Text => t!("Nota"), Kind::Film => t!("Montaje") } }
    /// The system symbol of each.
    pub fn symbol(self) -> &'static str { match self { Kind::Page => "macwindow", Kind::Image => "photo", Kind::Video => "film", Kind::Character => "person.crop.square", Kind::Text => "text.alignleft", Kind::Film => "film.stack" } }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Piece {
    pub id: String, pub kind: Kind, pub name: String, pub x: f64, pub y: f64, pub w: f64, pub h: f64,
    /// What was asked for, or the words of a note.
    pub prompt: String,
    /// The whole prompt a model wrote out of it, which is what the picture or the clip was made with.
    pub detail: String,
    /// What that prompt was written for (`make::key`).
    pub wrote: String,
    /// The source of a design.
    pub html: String,
    /// The picture or the video, inside the folder of its canvas, and the picture that stands for a video.
    pub file: Option<String>, pub poster: Option<String>,
    pub client: Option<Client>, pub model: Option<String>,
    pub ratio: String, pub seconds: u32, pub limit: u32,
    /// The SwiftUI made from this source. It goes when the source changes.
    pub swift: Option<String>,
    /// Of a video: "720p", or "480p" for a quick draft («360p» in the old canvases).
    pub quality: Option<String>,
    /// The states it has had, the one it shows among them.
    pub versions: Vec<Version>, pub now: Option<u32>,
    /// The clips of a film, in order, and its music.
    pub shots: Vec<Shot>, pub music: Option<String>, pub song: Option<String>, pub loud: Option<f64>,
    /// Kept still, or out of sight, by the user. A model does not touch what is locked.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub locked: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
    /// It is a component, or one of its variants: designs take it from here.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Part>,
    /// The height of a design was set by hand. Without it, it is as tall as what is in it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub sized: bool,
}
impl Default for Piece {
    fn default() -> Piece {
        Piece { id: id(), kind: Kind::Page, name: String::new(), x: 0.0, y: 0.0, w: 1280.0, h: 832.0, prompt: String::new(), detail: String::new(), wrote: String::new(), html: String::new(), file: None, poster: None, client: None, model: None,
            ratio: "1:1".into(), seconds: 6, limit: 25, swift: None, quality: None, versions: vec![], now: None, shots: vec![], music: None, song: None, loud: None, locked: false, hidden: false, part: None, sized: false }
    }
}
/// Which component a design is, and which of its looks: «Botón» · «Oscuro».
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct Part { pub name: String, pub variant: String }
/// One state of a piece, to go back to it or to see it beside the others.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Version {
    pub n: u32, pub said: String, pub date: f64, pub html: String, pub swift: Option<String>, pub file: Option<String>, pub poster: Option<String>,
    pub ratio: Option<String>, pub w: Option<f64>, pub h: Option<f64>, pub client: Option<Client>, pub model: Option<String>, pub detail: String,
}
/// A clip inside a film. Of a picture, `to` is how long it stays.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Shot { pub id: String, pub piece: String, pub from: f64, pub to: Option<f64>, pub fade: Option<f64>, pub mute: bool }
pub const STILL: f64 = 3.0;
/// The fewest seconds of a clip.
pub const SHORTEST: f64 = 0.2;

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum When { #[default] Press, Over, Wait }
impl When { pub const ALL: [When; 3] = [When::Press, When::Over, When::Wait]; pub fn title(self) -> &'static str { match self { When::Press => t!("Al pulsar"), When::Over => t!("Al pasar el puntero"), When::Wait => t!("Después de un momento") } } }
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum How { #[default] Push, Fade, Rise, Cut }
impl How { pub const ALL: [How; 4] = [How::Push, How::Fade, How::Rise, How::Cut]; pub fn title(self) -> &'static str { match self { How::Push => t!("Deslizar"), How::Fade => t!("Fundido"), How::Rise => t!("Subir"), How::Cut => t!("Al instante") } } }
/// A way from one screen to another, as in a prototype.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Hop { pub id: String, pub from: String, /// Where the element is in the source. Without it, the whole screen.
    pub path: Option<String>, pub name: String, pub to: String, pub when: When, pub how: How, pub after: f64 }
/// What goes into what: a note, a picture or a character is used by the piece at the other end.
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
pub struct Wire { pub from: String, pub to: String,
    /// What it is for in a clip, when the user says it.
    #[serde(default, skip_serializing_if = "Role::auto")]
    pub role: Role }
impl Wire { pub fn of(from: &str, to: &str) -> Wire { Wire { from: from.into(), to: to.into(), role: Role::Auto } } }
/// The first frame of a clip, the last one, or something to look like. By itself it is worked out from what else is connected.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Role { #[default] Auto, First, Last, Look }
impl Role { fn auto(&self) -> bool { *self == Role::Auto } }

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Board { pub id: String, pub name: String, pub pieces: Vec<Piece>, pub links: Vec<Wire>, pub hops: Vec<Hop>, pub updated: f64, /// The path of its project. Without one it is free.
    pub project: Option<String>,
    /// What it is for. The canvases from before say nothing, and what they hold says it for them (`Board::area`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    /// The versions of the whole canvas, and the one it was last on.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<marks::Mark>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mark: Option<u32> }
impl Default for Board { fn default() -> Board { Board { id: id(), name: String::new(), pieces: vec![], links: vec![], hops: vec![], updated: now(), project: None, area: None, marks: vec![], mark: None } } }

/// The two workshops of the canvas: interfaces, or pictures and videos. One surface and one format serve both, so a picture made in
/// one can be used in the other; what changes is what each offers.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum Area { #[default] Design, Media }
impl Area { pub fn named(self) -> &'static str { match self { Area::Design => t!("Diseño"), Area::Media => t!("Medios") } } }
impl Board {
    pub fn area(&self) -> Area {
        self.area.unwrap_or_else(|| {
            let media = self.pieces.iter().filter(|p| p.made() || p.kind == Kind::Film).count();
            let pages = self.pieces.iter().filter(|p| p.kind == Kind::Page).count();
            if media > pages { Area::Media } else { Area::Design }
        })
    }
}

/// The free gap left between two pieces.
const GAP: f64 = 90.0;

impl Piece {
    pub fn new(kind: Kind, name: &str, x: f64, y: f64, w: f64, h: f64) -> Piece { Piece { kind, name: name.into(), x, y, w, h, ..Piece::default() } }
    pub fn empty(&self) -> bool {
        match self.kind { Kind::Text => self.prompt.is_empty(), Kind::Page => self.html.is_empty(), Kind::Film => self.shots.is_empty(), _ => self.file.is_none() }
    }
    /// It is made with a prompt and what is connected to it.
    pub fn made(&self) -> bool { matches!(self.kind, Kind::Image | Kind::Video | Kind::Character) }
    pub fn shape(&mut self, ratio: &str) {
        let Some((a, b)) = sides(ratio) else { return };
        self.ratio = ratio.into();
        // The same area for all, so none looks more important than another.
        let (k, area, middle) = (a / b, if self.kind == Kind::Video { 190_000.0 } else { 130_000.0 }, (self.x + self.w / 2.0, self.y + self.h / 2.0));
        self.w = (area * k).sqrt().round();
        self.h = (self.w / k).round();
        self.x = (middle.0 - self.w / 2.0).round();
        self.y = (middle.1 - self.h / 2.0).round();
    }
    pub fn number(&self) -> u32 { self.now.unwrap_or(1) }
    /// Nothing while there is only one.
    pub fn label(&self) -> String { if self.versions.len() > 1 { format!("v{}", self.number()) } else { String::new() } }
    fn state(&self, n: u32, said: &str, date: f64) -> Version {
        let page = self.kind == Kind::Page;
        Version { n, said: said.into(), date, html: self.html.clone(), swift: self.swift.clone(), file: self.file.clone(), poster: self.poster.clone(), ratio: (!page).then(|| self.ratio.clone()),
            w: (!page).then_some(self.w), h: (!page).then_some(self.h), client: self.client, model: self.model.clone(), detail: self.detail.clone() }
    }
    /// The one it shows may have got its Swift since it was kept.
    fn kept(&self) -> Vec<Version> {
        let mut all = if self.versions.is_empty() { vec![self.state(1, t!("Original"), now())] } else { self.versions.clone() };
        if let Some(i) = all.iter().position(|v| v.n == self.number()) { all[i] = self.state(self.number(), &all[i].said, all[i].date); }
        all
    }
    /// Changes what it shows and leaves what there was as the version before.
    pub fn renew(&mut self, said: &str, change: impl FnOnce(&mut Piece)) {
        if self.empty() { return change(self); }
        let mut all = self.kept();
        change(self);
        let n = all.last().map_or(0, |v| v.n) + 1;
        all.push(self.state(n, said, now()));
        if all.len() > 40 { all.drain(..all.len() - 40); }
        (self.versions, self.now) = (all, Some(n));
    }
    pub fn show(&mut self, n: u32) {
        let all = self.kept();
        if n == self.number() { return; }
        let Some(old) = all.iter().find(|v| v.n == n).cloned() else { return };
        (self.versions, self.now) = (all, Some(n));
        self.wear(&old);
    }
    pub fn wear(&mut self, old: &Version) {
        (self.html, self.swift, self.file, self.poster, self.client, self.model) = (old.html.clone(), old.swift.clone(), old.file.clone(), old.poster.clone(), old.client, old.model.clone());
        self.detail = old.detail.clone();
        if let Some(r) = &old.ratio { self.ratio = r.clone(); }
        if let (Some(w), Some(h)) = (old.w, old.h) { (self.w, self.h) = (w, h); }
    }
}
/// «16:9» as two numbers.
pub fn sides(ratio: &str) -> Option<(f64, f64)> {
    let (a, b) = ratio.split_once(':')?;
    let (a, b): (f64, f64) = (a.parse().ok()?, b.parse().ok()?);
    (a > 0.0 && b > 0.0).then_some((a, b))
}

impl Board {
    pub fn piece(&self, id: &str) -> Option<&Piece> { self.pieces.iter().find(|p| p.id == id) }
    pub fn piece_mut(&mut self, id: &str) -> Option<&mut Piece> { self.pieces.iter_mut().find(|p| p.id == id) }
    pub fn title(&self) -> String {
        if !self.name.is_empty() { return self.name.clone(); }
        self.pieces.iter().find(|p| p.kind != Kind::Text).map_or(t!("Lienzo").into(), |p| p.name.clone())
    }
    /// The looks of a component, in the order they were made.
    pub fn variants(&self, name: &str) -> Vec<&Piece> { self.pieces.iter().filter(|p| !p.empty() && p.part.as_ref().is_some_and(|x| x.name == name)).collect() }
    /// The components there are, each once.
    pub fn parts(&self) -> Vec<String> {
        let mut all: Vec<String> = vec![];
        for p in self.pieces.iter().filter(|p| !p.empty()).filter_map(|p| p.part.as_ref()) { if !all.contains(&p.name) { all.push(p.name.clone()); } }
        all
    }
    /// What can feed what. A chain that came back to its start would never end.
    pub fn allows(&self, from: &str, to: &str) -> bool {
        let (Some(a), Some(b)) = (self.piece(from), self.piece(to)) else { return false };
        from != to && !self.links.iter().any(|w| w.from == from && w.to == to) && !self.reaches(to, from) && feeds(a.kind, b.kind)
    }
    fn reaches(&self, from: &str, to: &str) -> bool {
        let (mut seen, mut next) = (HashSet::new(), vec![from.to_owned()]);
        while let Some(at) = next.pop() {
            if at == to { return true; }
            if seen.insert(at.clone()) { next.extend(self.links.iter().filter(|w| w.from == at).map(|w| w.to.clone())); }
        }
        false
    }
    pub fn sources(&self, id: &str) -> Vec<&Piece> { self.links.iter().filter(|w| w.to == id).filter_map(|w| self.piece(&w.from)).collect() }
    pub fn remove(&mut self, id: &str) {
        self.pieces.retain(|p| p.id != id);
        self.links.retain(|w| w.from != id && w.to != id);
        self.hops.retain(|h| h.from != id && h.to != id);
    }
    /// The films have every clip connected to them and no other. A new one goes at the end.
    pub fn splice(&mut self) {
        for i in 0..self.pieces.len() {
            if self.pieces[i].kind != Kind::Film { continue; }
            let clips: Vec<String> = self.sources(&self.pieces[i].id).iter().map(|p| p.id.clone()).collect();
            let old = &self.pieces[i].shots;
            let mut next: Vec<Shot> = old.iter().filter(|s| clips.contains(&s.piece)).cloned().collect();
            next.extend(clips.iter().filter(|c| !old.iter().any(|s| &s.piece == *c)).map(|c| Shot { id: id(), piece: c.clone(), ..Shot::default() }));
            if next != *old { self.pieces[i].shots = next; }
        }
    }
    /// The clips one after another, as they are connected, that end in that one.
    pub fn chain(&self, start: &str) -> Vec<String> {
        let mut all = vec![start.to_owned()];
        let mut seen: HashSet<String> = all.iter().cloned().collect();
        while let Some(before) = self.sources(&all[0]).iter().find(|p| p.kind == Kind::Video && !seen.contains(&p.id)).map(|p| p.id.clone()) { seen.insert(before.clone()); all.insert(0, before); }
        while let Some(after) = self.links.iter().filter(|w| Some(&w.from) == all.last()).filter_map(|w| self.piece(&w.to)).find(|p| p.kind == Kind::Video && !seen.contains(&p.id)).map(|p| p.id.clone()) { seen.insert(after.clone()); all.push(after); }
        all
    }
    fn hit(&self, x: f64, y: f64, w: f64, h: f64) -> Option<&Piece> { self.pieces.iter().find(|p| p.x < x + w + GAP / 2.0 && p.x + p.w + GAP / 2.0 > x && p.y < y + h + GAP / 2.0 && p.y + p.h + GAP / 2.0 > y) }
    /// A free place beside what there is: at the right of `after`, or of everything.
    pub fn place(&self, w: f64, h: f64, after: Option<&str>, joined: bool) -> (f64, f64) {
        if self.pieces.is_empty() { return (0.0, 0.0); }
        if let Some(near) = after.and_then(|a| self.piece(a)) {
            let mut spot = (near.x + near.w + GAP, near.y);
            // To the right until it covers nothing. One that will be joined goes under what is in the way, when that is nearer:
            // its line would pass behind it and seem to come out of it.
            while let Some(hit) = self.hit(spot.0, spot.1, w, h) {
                let (down, side) = (hit.y + hit.h + GAP, hit.x + hit.w + GAP);
                if joined && down - spot.1 <= side - spot.0 { spot.1 = down } else { spot.0 = side }
            }
            return spot;
        }
        (self.pieces.iter().map(|p| p.x + p.w).fold(f64::MIN, f64::max) + GAP, self.pieces.iter().map(|p| p.y).fold(f64::MAX, f64::min))
    }
    /// The first free place right under a piece.
    pub fn under(&self, top: &str, w: f64, h: f64) -> (f64, f64) {
        let Some(t) = self.piece(top) else { return self.place(w, h, None, false) };
        let mut y = t.y + t.h + GAP;
        while let Some(hit) = self.hit(t.x, y, w, h) { y = hit.y + hit.h + GAP; }
        (t.x, y)
    }
}
/// Whether one kind can go into another.
pub fn feeds(a: Kind, b: Kind) -> bool {
    use Kind::*;
    match (a, b) {
        (Video, Film) | (Image, Film) => true,
        (Film, _) | (_, Film) => false,
        (_, Text) | (Page, Image) | (Page, Video) | (Page, Character) | (Video, Image) | (Video, Character) | (Video, Page) => false,
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn board(kinds: &[Kind]) -> Board {
        let mut b = Board::default();
        for (i, k) in kinds.iter().enumerate() { let mut p = Piece::new(*k, k.named(), i as f64 * 400.0, 0.0, 300.0, 200.0); p.id = i.to_string(); b.pieces.push(p); }
        b
    }
    #[test]
    fn wires_follow_the_kinds_and_never_close_a_loop() {
        let mut b = board(&[Kind::Image, Kind::Video, Kind::Film, Kind::Page]);
        assert!(b.allows("0", "1") && b.allows("1", "2") && b.allows("0", "3") && !b.allows("1", "0") && !b.allows("2", "1") && !b.allows("3", "1") && !b.allows("0", "0"));
        b.links.push(Wire::of("0", "1"));
        assert!(!b.allows("0", "1"));
        b.pieces[0].kind = Kind::Video;
        assert!(!b.allows("1", "0"));
    }
    #[test]
    fn a_new_piece_takes_a_free_place() {
        let b = board(&[Kind::Image, Kind::Image]);
        assert_eq!(Board::default().place(10.0, 10.0, None, false), (0.0, 0.0));
        assert_eq!(b.place(300.0, 200.0, None, false), (790.0, 0.0));
        // Beside the first is taken: further right, or under it when it will be joined and that is nearer.
        assert_eq!(b.place(300.0, 200.0, Some("0"), false), (790.0, 0.0));
        assert_eq!(b.place(300.0, 200.0, Some("0"), true), (390.0, 290.0));
        assert_eq!(b.under("0", 300.0, 200.0), (0.0, 290.0));
    }
    #[test]
    fn versions_keep_what_there_was() {
        let mut p = Piece::new(Kind::Page, "A", 0.0, 0.0, 100.0, 100.0);
        p.renew("first", |p| p.html = "one".into());
        assert!(p.versions.is_empty() && p.label().is_empty());
        p.renew("second", |p| p.html = "two".into());
        assert_eq!((p.versions.len(), p.number(), p.label().as_str(), p.versions[0].said.as_str()), (2, 2, "v2", "Original"));
        p.show(1);
        assert_eq!((p.html.as_str(), p.number()), ("one", 1));
        p.show(2);
        assert_eq!(p.html, "two");
        for i in 0..60 { p.renew("x", |p| p.html = i.to_string()); }
        assert_eq!(p.versions.len(), 40);
    }
    #[test]
    fn films_hold_what_is_connected_in_its_order() {
        let mut b = board(&[Kind::Video, Kind::Video, Kind::Film]);
        for from in ["1", "0"] { b.links.push(Wire::of(from, "2")); }
        b.splice();
        assert_eq!(b.pieces[2].shots.iter().map(|s| s.piece.as_str()).collect::<Vec<_>>(), ["1", "0"]);
        b.links.remove(0);
        b.splice();
        assert_eq!(b.pieces[2].shots.len(), 1);
        b.links.push(Wire::of("0", "1"));
        assert_eq!(b.chain("1"), ["0", "1"]);
        b.remove("0");
        assert!(b.links.is_empty() && b.pieces.len() == 2);
    }
    #[test]
    fn a_ratio_keeps_the_area_and_the_middle() {
        let mut p = Piece::new(Kind::Image, "A", 0.0, 0.0, 360.0, 360.0);
        p.shape("16:9");
        assert!((p.w * p.h - 130_000.0).abs() < 1_000.0 && (p.x + p.w / 2.0 - 180.0).abs() <= 1.0);
        p.shape("nada");
        assert_eq!(p.ratio, "16:9");
    }
}
