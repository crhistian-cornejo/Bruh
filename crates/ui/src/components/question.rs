//! A question that waits for an answer, made of pieces: a frame with its words sunk in it, its buttons raised as keys along the foot,
//! and its sign on a piece of its own, cut out of the corner. What is behind shows through the cut, so both pieces are drawn by hand.
use crate::{finish::{edge_light, lip}, icons::icon, motion::{Tap, tap, tint}, theme::{Look, corner, shadow}};
use gpui::{prelude::*, *};

type Dot = (f32, f32);

/// The measures of one. Everything in it lines up with `air`, its words and its sign alike.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Cut {
    /// From the frame to what is sunk in it, and between the two pieces.
    pub rim: f32, pub gap: f32,
    /// From the left of it all to the words.
    pub air: f32, pub foot: f32, pub sign: f32, pub round: f32, pub key: f32, pub words: f32,
    /// How much the edge between the pieces leans.
    pub lean: f32,
}
impl Cut {
    /// Over the window or in a conversation.
    pub const FULL: Cut = Cut { rim: 4.0, gap: 4.0, air: 16.0, foot: 44.0, sign: 18.0, round: 14.0, key: 28.0, words: 12.5, lean: 15.0 };
    /// In a bar or a list, where it takes the place of a row.
    pub const SMALL: Cut = Cut { rim: 3.0, gap: 3.0, air: 11.0, foot: 36.0, sign: 15.0, round: 11.0, key: 24.0, words: 11.5, lean: 12.0 };
    /// Where the piece of the sign ends, along its top and along its foot.
    fn piece(&self) -> (f32, f32) { let top = self.air + self.sign + self.air * 0.5; (top, top + self.lean) }
    /// What the piece and the cut take of the foot.
    pub fn taken(&self) -> f32 { self.piece().1 + self.gap * 1.5 + 2.0 }
    /// How tall the piece of the sign is.
    pub fn tall(&self) -> f32 { self.foot - self.rim - self.gap }
    /// The frame and the piece of the sign, each as the line around it.
    pub fn outlines(&self, w: f32, h: f32) -> [Vec<Dot>; 2] {
        const E: f32 = 0.5;
        let (l, r, t, b) = (E, w - E, E, h - E);
        let (mine, yours) = (h - self.foot + self.rim - E, h - self.foot + self.rim + self.gap + E);
        let (top, foot) = self.piece();
        // The cut is as wide across its slope as it is along its flat part.
        let slope = (foot - top) / (b - yours);
        let wide = (self.gap + 2.0 * E) * (1.0 + slope * slope).sqrt();
        let edge = |y: f32| top + slope * (y - yours);
        // Drawn as a line, so it takes the corners the user chose by itself.
        let (round, tight) = (corner::eased(self.round), corner::eased(self.round * 0.55));
        [
            rounded(&[(l, t, round), (r, t, round), (r, b, round), (edge(b) + wide, b, round), (edge(mine) + wide, mine, round), (l, mine, round)]),
            rounded(&[(l, yours, round), (edge(yours), yours, round), (edge(b), b, tight), (l, b, round)]),
        ]
    }
}
/// A shape by its corners, each with its own curve, and no curve longer than half of the side it is on.
fn rounded(corners: &[(f32, f32, f32)]) -> Vec<Dot> {
    let n = corners.len();
    let mut all = Vec::with_capacity(n * 11);
    for i in 0..n {
        let (a, p, b) = (corners[(i + n - 1) % n], corners[i], corners[(i + 1) % n]);
        let way = |q: (f32, f32, f32)| { let (x, y) = (q.0 - p.0, q.1 - p.1); let long = x.hypot(y).max(0.001); ((x / long, y / long), long) };
        let ((u, one), (v, two)) = (way(a), way(b));
        let half = (u.0 * v.0 + u.1 * v.1).clamp(-1.0, 1.0).acos() / 2.0;
        let back = (p.2 / half.tan().max(0.001)).min(one / 2.0).min(two / 2.0);
        let (from, to) = ((p.0 + u.0 * back, p.1 + u.1 * back), (p.0 + v.0 * back, p.1 + v.1 * back));
        // A cubic that is a circle to the eye, for as much as it turns.
        let pull = back * half.tan() * 4.0 / 3.0 * ((std::f32::consts::PI - 2.0 * half) / 4.0).tan();
        let (c, d) = ((from.0 - u.0 * pull, from.1 - u.1 * pull), (to.0 - v.0 * pull, to.1 - v.1 * pull));
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            let s = 1.0 - t;
            let at = |i: fn(Dot) -> f32| s * s * s * i(from) + 3.0 * s * s * t * i(c) + 3.0 * s * t * t * i(d) + t * t * t * i(to);
            all.push((at(|p| p.0), at(|p| p.1)));
        }
    }
    all
}

/// The colours of its pieces, which come from the theme: the frame, what is sunk in it and the line around both.
#[derive(Clone, Copy)]
pub struct Coat { pub frame: Hsla, pub sunk: Hsla, pub line: Hsla }
impl Coat {
    pub fn of(l: &Look) -> Coat {
        let float = l.float.opacity(1.0);
        if l.paper.l < 0.5 { Coat { frame: tint(float, l.ink, 0.055), sunk: tint(float, black(), 0.34), line: l.ink.opacity(0.13) } }
        else { Coat { frame: tint(float, l.ink, 0.055), sunk: float, line: l.ink.opacity(0.13) } }
    }
}

/// Which of its keys it is.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { /// Leaves things as they are.
    Keep, /// What is expected.
    Yes, /// What takes something away.
    Loses }
impl Key {
    /// Its ground and its words.
    pub fn paint(self, l: &Look) -> (Hsla, Hsla) {
        let night = l.paper.l < 0.5;
        match self {
            Key::Keep => (if night { tint(l.float.opacity(1.0), l.ink, 0.13) } else { l.float.opacity(1.0) }, l.ink),
            Key::Yes => (l.main, l.on_main),
            Key::Loses => (l.bad, if night { tint(l.bad, black(), 0.86) } else { white() }),
        }
    }
}
/// A raised key: light on its top edge, shade under it, and it goes down when it is pressed.
pub fn key(id: impl Into<ElementId>, words: impl Into<SharedString>, kind: Key, cut: Cut, cx: &App) -> Tap {
    let (l, words) = (Look::of(cx), words.into());
    let said = words.clone();
    let round = cut.key * 0.29;
    let ring = l.ink.opacity(0.3);
    tap(id, move |p, _, _| {
        let night = l.paper.l < 0.5;
        let (ground, ink) = kind.paint(&l);
        let up = tint(ground, white(), if night { 0.05 } else { 0.10 } + 0.05 * p.light);
        let ground = if kind == Key::Keep && !night { tint(ground, l.ink, 0.045 + 0.03 * p.light) } else { ground };
        let edge = if kind == Key::Keep { l.ink.opacity(if night { 0.05 } else { 0.17 }) } else { black().opacity(0.14) };
        div().relative().h(px(cut.key)).w_full().px(px(cut.key * 0.43)).flex().items_center().justify_center().whitespace_nowrap().rounded(px(round)).border_1().border_color(edge)
            .bg(linear_gradient(180.0, linear_color_stop(up, 0.0), linear_color_stop(ground, 1.0)))
            .when(!p.held, |d| d.shadow(vec![shadow(if night { 0.9 } else { 0.22 }, 1.5, 1.5)])).when(p.held, |d| d.top(px(1.0)))
            .text_size(px(cut.words)).line_height(px(cut.words + 4.0)).font_weight(if kind == Key::Keep { FontWeight::MEDIUM } else { FontWeight::SEMIBOLD }).text_color(ink)
            .child(lip(round, -1.0, white().opacity(if night { if kind == Key::Keep { 0.12 } else { 0.35 } } else if kind == Key::Keep { 0.9 } else { 0.25 })))
            .child(words)
    }).h(px(cut.key)).rounded(px(round)).aria_label(said).focusable().tab_stop(true).focus_visible(move |s| s.bg(ring))
}

/// The question. It is as wide as it is given, and as tall as its words.
#[derive(IntoElement)]
pub struct Question { sign: SharedString, ink: Option<Hsla>, title: SharedString, says: Vec<SharedString>, cut: Cut, body: Vec<AnyElement>, keys: Vec<AnyElement>, aside: Option<AnyElement> }
impl Question {
    pub fn new(sign: impl Into<SharedString>, title: impl Into<SharedString>) -> Question {
        Question { sign: sign.into(), ink: None, title: title.into(), says: vec![], cut: Cut::FULL, body: vec![], keys: vec![], aside: None }
    }
    /// The colour of its sign: red for what is lost, orange for what needs a thought.
    pub fn ink(mut self, ink: Hsla) -> Question { self.ink = Some(ink); self }
    pub fn small(mut self) -> Question { self.cut = Cut::SMALL; self }
    /// What happens if it is so, a line each.
    pub fn says(mut self, words: impl Into<SharedString>) -> Question { let words = words.into(); if !words.is_empty() { self.says.push(words); } self }
    /// Under its words: what it is about, or where it is answered.
    pub fn with(mut self, body: impl IntoElement) -> Question { self.body.push(body.into_any_element()); self }
    /// Beside its sign, before the keys.
    pub fn aside(mut self, one: impl IntoElement) -> Question { self.aside = Some(one.into_any_element()); self }
    /// From left to right: the one that changes nothing goes first.
    pub fn key(mut self, key: impl IntoElement) -> Question { self.keys.push(key.into_any_element()); self }
}
impl RenderOnce for Question {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, Question { sign, ink, title, says, cut, body, keys, aside }) = (Look::of(cx), self);
        let (coat, night, full) = (Coat::of(&l), l.paper.l < 0.5, cut == Cut::FULL);
        let pieces = canvas(|_, _, _| {}, move |b, _, window, _| {
            for shape in cut.outlines(f32::from(b.size.width), f32::from(b.size.height)) {
                let points: Vec<_> = shape.into_iter().map(|(x, y)| b.origin + point(px(x), px(y))).collect();
                let (mut fill, mut edge) = (PathBuilder::fill(), PathBuilder::stroke(px(1.0)));
                fill.add_polygon(&points, true);
                edge.add_polygon(&points, true);
                if let Ok(path) = fill.build() { window.paint_path(path, coat.frame); }
                if let Ok(path) = edge.build() { window.paint_path(path, coat.line); }
            }
        }).absolute().inset_0();
        let inside = cut.air - cut.rim - 1.0;
        let sunk = div().relative().mx(px(cut.rim)).mt(px(cut.rim)).px(px(inside)).py(px(if full { 13.0 } else { 8.0 })).flex().flex_col().gap(px(if full { 4.0 } else { 2.0 }))
            .rounded(px(corner::undone((corner::eased(cut.round) - cut.rim).max(0.0)))).bg(coat.sunk).border_1().border_color(if night { black().opacity(0.35) } else { l.ink.opacity(0.09) })
            .when(!title.is_empty(), |d| d.child(div().w_full().text_size(px(if full { 14.0 } else { 12.0 })).line_height(px(if full { 19.0 } else { 16.0 })).font_weight(FontWeight::SEMIBOLD).map(|d| if full { d } else { d.truncate() }).child(title)))
            .children(says.into_iter().map(|words| div().w_full().text_size(px(if full { 12.5 } else { 11.5 })).line_height(px(if full { 18.0 } else { 15.0 })).text_color(l.soft).child(words)))
            .children(body.into_iter().map(|one| div().w_full().pt(px(if full { 6.0 } else { 3.0 })).child(one)));
        let foot = div().relative().h(px(cut.foot)).w_full().flex().items_center()
            // In the middle of its piece, which is lower than the foot.
            .child(div().flex_none().w(px(cut.taken())).h_full().pl(px(cut.air)).pt(px(cut.foot - cut.tall())).flex().items_center().child(icon(&sign).size(px(cut.sign)).text_color(ink.unwrap_or(l.ink))))
            .child(div().flex_1().min_w_0().pl(px(6.0)).flex().items_center().overflow_hidden().children(aside))
            .child(div().flex_none().pr(px(cut.rim + 4.0)).flex().items_center().gap(px(if full { 7.0 } else { 5.0 })).children(keys));
        div().relative().w_full().flex().flex_col().text_color(l.ink).child(pieces).child(lip(corner::undone(corner::eased(cut.round)), 0.0, edge_light(&l))).child(sunk).child(foot)
    }
}

#[cfg(test)]
mod tests {
    use super::{Coat, Cut, Dot, Key};
    use crate::theme::Look;
    use gpui::{Hsla, Rgba};

    fn apart(a: &[Dot], b: &[Dot]) -> f32 { a.iter().flat_map(|p| b.iter().map(move |q| (p.0 - q.0).hypot(p.1 - q.1))).fold(f32::MAX, f32::min) }
    #[test]
    fn the_pieces_never_touch_and_stay_inside() {
        for cut in [Cut::FULL, Cut::SMALL] { for (w, h) in [(224.0, 72.0), (380.0, 120.0), (660.0, 300.0)] {
            let [frame, piece] = cut.outlines(w, h);
            assert!(frame.iter().chain(&piece).all(|p| p.0 >= 0.49 && p.1 >= 0.49 && p.0 <= w - 0.49 && p.1 <= h - 0.49), "{w}x{h}");
            let gap = apart(&frame, &piece);
            assert!(gap >= cut.gap * 0.95 && gap <= cut.gap + 2.5, "{w}x{h}: {gap}");
            // The sign is over its piece and the keys start past the cut.
            assert!(piece.iter().map(|p| p.0).fold(0.0, f32::max) >= cut.air + cut.sign + 4.0);
            assert!(frame.iter().filter(|p| p.1 > h - 1.0).map(|p| p.0).fold(f32::MAX, f32::min) <= cut.taken() + cut.round);
        } }
    }
    /// As WCAG counts it.
    fn contrast(a: Hsla, b: Hsla) -> f32 {
        let light = |c: Hsla| { let c: Rgba = c.into(); let f = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }; 0.2126 * f(c.r) + 0.7152 * f(c.g) + 0.0722 * f(c.b) };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
    #[test]
    fn its_words_are_read_by_day_and_by_night() {
        for l in [Look::new(false), Look::new(true)] {
            let coat = Coat::of(&l);
            assert!(contrast(l.ink, coat.sunk) >= 7.0 && contrast(l.soft, coat.sunk) >= 4.5);
            for key in [Key::Keep, Key::Yes, Key::Loses] { let (ground, ink) = key.paint(&l); assert!(contrast(ground, ink) >= 4.5, "{key:?} {}", contrast(ground, ink)); }
        }
    }
}
