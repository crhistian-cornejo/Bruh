//! What the field offers for the word being written, as one list for all: a card by the word, the name of each group, and rows of
//! two lines whose light goes from one to the next. «@» (`crew::mention`), «/» and «#» (`typing::suggest`) say what goes in it.
use crate::{feel::{Moving, glide, stir}, look::*, room::Room};
use bruh_ui::components::fading;
use gpui::{prelude::*, *};

pub const WIDE: f32 = 320.0;
pub const ROW: f32 = 42.0;
pub const HEAD: f32 = 25.0;
const PAD: f32 = 5.0;
const AIR: f32 = 6.0;
/// The most that is seen at once, with the last row half out to say that there are more.
const MOST: f32 = PAD + HEAD + ROW * 7.5;
/// With less than this under the word the card goes over it.
const LEAST: f32 = PAD + HEAD + ROW * 3.5;

/// Which row is lit, and how far the list was rolled.
pub struct Light { pub at: usize, spot: Moving, scroll: ScrollHandle, tops: Vec<f32> }
impl Default for Light { fn default() -> Self { Light { at: 0, spot: Moving::new(PAD), scroll: ScrollHandle::new(), tops: vec![] } } }
impl Light {
    /// Another list: it begins at its first row.
    pub fn first(&mut self) { self.at = 0; self.tops.clear(); self.scroll.set_offset(point(px(0.0), px(0.0))); }
    pub fn step(&mut self, by: i32) {
        let count = self.tops.len();
        if count == 0 { return; }
        self.at = (self.at as i32 + by).rem_euclid(count as i32) as usize;
        let (at, room) = (f32::from(-self.scroll.offset().y), f32::from(self.scroll.bounds().size.height));
        self.scroll.set_offset(point(px(0.0), px(-reach(&self.tops, self.at, at, room))));
    }
}
/// How far to roll for that row to be whole in a card this tall, moving the least. The first of a group brings the name of it.
pub fn reach(tops: &[f32], i: usize, at: f32, room: f32) -> f32 {
    let before = if i == 0 { 0.0 } else { tops[i - 1] + ROW };
    if before < at + AIR { (before - AIR).max(0.0) } else if tops[i] + ROW + PAD > at + room { tops[i] + ROW + PAD - room } else { at }
}
/// Where each row goes, and how tall they are all together: `heads` has the name of the group that begins at each one.
pub fn plan(heads: &[Option<SharedString>]) -> (Vec<f32>, f32) {
    let mut y = PAD;
    let tops = heads.iter().map(|h| { if h.is_some() { y += HEAD; } let top = y; y += ROW; top }).collect();
    (tops, y + PAD)
}

/// A row: its picture, its name and, under it, what it is.
pub struct Face { pub id: SharedString, pub picture: AnyElement, pub name: SharedString, pub detail: SharedString }
/// A sign in the place of the picture, in the soft ink of what goes with a name.
pub fn sign(icon: &str, l: &Look) -> AnyElement { glyph(icon, 16.0, l.soft).into_any_element() }
/// The same with the dot that says whether it is there.
pub fn there(icon: &str, here: bool, l: &Look) -> AnyElement {
    div().relative().child(glyph(icon, 16.0, l.soft)).child(div().absolute().right(px(-3.0)).bottom(px(-2.0)).size(px(8.0)).rounded_full().border(px(1.5)).border_color(ground(l)).bg(if here { l.good } else { l.soft })).into_any_element()
}

/// The name of a group, over the row that goes at `top`.
pub fn head(words: SharedString, top: f32, l: &Look) -> AnyElement {
    div().absolute().left(px(PAD + 8.0)).right(px(PAD)).top(px(top - HEAD)).h(px(HEAD)).pb(px(5.0)).flex().items_end().text_size(text::SMALL).line_height(px(14.0)).text_color(l.soft).child(words).into_any_element()
}
/// What a row says: its picture beside its name, and what it is under it. What does not fit dies away at the end.
pub fn words(picture: AnyElement, name: SharedString, detail: SharedString, l: &Look) -> Div {
    let plain = detail.is_empty();
    div().flex_1().min_w_0().h_full().flex().items_center().gap(px(10.0))
        .child(div().w(px(20.0)).h_full().flex_none().flex().justify_center().map(|d| if plain { d.items_center() } else { d.pt(px(6.0)) }).child(picture))
        .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0))
            .child(div().w_full().flex().text_size(text::BODY).line_height(px(16.0)).child(fading(name)))
            .when(!plain, |d| d.child(div().w_full().flex().text_size(text::NOTE).line_height(px(15.0)).text_color(l.soft).child(fading(detail)))))
}

/// Where the card goes, from the corner of the field: how far along, and how far from its top or from its foot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Seat { Under(f32, f32), Over(f32, f32) }
/// `word` is where what is written begins, `field` the field, and `high` the window.
fn seat(word: (f32, f32, f32), field: (f32, f32, f32, f32), high: f32, wanted: f32) -> (Seat, f32) {
    let (x, top, tall) = word;
    let (left, above, wide, end) = (field.0, field.1, field.2, field.1 + field.3);
    let along = (x - left).clamp(0.0, (wide - WIDE).max(0.0));
    let under = high - (top + tall) - 2.0 * AIR;
    let over = top - 2.0 * AIR - 40.0;
    if under >= wanted.min(LEAST) { (Seat::Under(along, top + tall + AIR - above), wanted.min(under)) } else { (Seat::Over(along, end - top + AIR), wanted.min(over.max(ROW))) }
}

/// The card with its rows. `draw` makes the ones in sight and no more: there may be hundreds of skills. `foot` goes under them all.
#[allow(clippy::too_many_arguments)]
pub fn card(room: &mut Room, from: usize, title: SharedString, empty: SharedString, heads: Vec<Option<SharedString>>, light: &mut Light, foot: Option<(f32, AnyElement)>, mut draw: impl FnMut(&mut Room, usize, &mut Window, &mut Context<Room>) -> Face,
    lit: impl Fn(&mut Room, usize) -> bool + Clone + 'static, take: impl Fn(&mut Room, usize, &mut Window, &mut Context<Room>) + Clone + 'static, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let (tops, all) = plan(&heads);
    light.at = light.at.min(heads.len().saturating_sub(1));
    light.tops = tops.clone();
    let goal = tops.get(light.at).copied().unwrap_or(PAD);
    if cx.reduce_motion() { light.spot.jump(goal) } else { light.spot.to(goal, glide()) }
    if light.spot.moving() { window.request_animation_frame(); }
    let bare = heads.is_empty();
    let list = if bare { PAD * 2.0 + HEAD + 34.0 } else { all.min(MOST) };
    let under = foot.as_ref().map_or(0.0, |f| f.0);

    // The place of the word: the letter it begins with may not be drawn yet, and where it goes is known.
    let field = room.parts.typing.composer_at.get();
    let word = room.fields.text.read(cx).range_to_bounds(&(from..from)).unwrap_or(field);
    let n = |v: Pixels| f32::from(v);
    let (seat, tall) = seat((n(word.left()), n(word.top()), n(window.line_height())), (n(field.left()), n(field.top()), n(field.size.width), n(field.size.height)), n(window.viewport_size().height), list + under + 2.0);
    let (list, wide) = ((tall - under - 2.0).max(0.0), WIDE.min(n(field.size.width).max(200.0)));

    let rolled = f32::from(-light.scroll.offset().y);
    let seen = |top: f32| top + ROW > rolled - ROW && top < rolled + list + ROW;
    let mut rows: Vec<AnyElement> = vec![];
    for (i, head) in heads.iter().enumerate() {
        let top = tops[i];
        if !seen(top) { continue; }
        if let Some(words) = head { rows.push(self::head(words.clone(), top, &l)); }
        let face = draw(room, i, window, cx);
        let (on, go) = (lit.clone(), take.clone());
        rows.push(stir(face.id.clone(), div().id(face.id).absolute().left(px(PAD)).right(px(PAD)).top(px(top)).h(px(ROW)).px(px(8.0)).flex().items_center().cursor_pointer()
            .child(words(face.picture, face.name, face.detail, &l))
            .on_mouse_move(cx.listener(move |room, _, _, cx| if on(room, i) { cx.notify(); }))
            .on_click(cx.listener(move |room, _, window, cx| go(room, i, window, cx)))).into_any_element());
    }
    let inside = if bare {
        div().w_full().h(px(list)).p(px(PAD)).child(div().h(px(HEAD)).px(px(8.0)).pb(px(5.0)).flex().items_end().text_size(text::SMALL).line_height(px(14.0)).text_color(l.soft).child(title))
            .child(div().h(px(34.0)).px(px(8.0)).flex().items_center().text_size(text::BODY).child(empty)).into_any_element()
    } else {
        let shine = div().absolute().left(px(PAD)).right(px(PAD)).top(px(light.spot.value())).h(px(ROW)).rounded(corner::ROW).bg(l.ink.opacity(0.06));
        let list = div().id("offered").w_full().h(px(list)).overflow_y_scroll().track_scroll(&light.scroll).child(div().relative().w_full().h(px(all)).child(shine).children(rows));
        let scroll = light.scroll.clone();
        crate::frost::fade_edges(list, move |_| {
            let at = f32::from(-scroll.offset().y);
            let (top, foot) = crate::frost::bands(at, f32::from(scroll.max_offset().y) - at);
            (px(top), px(foot))
        }).into_any_element()
    };
    div().absolute().w(px(wide)).map(|d| match seat { Seat::Under(x, y) => d.left(px(x)).top(px(y)), Seat::Over(x, y) => d.left(px(x)).bottom(px(y)) })
        .rounded(px(CORNER)).bg(ground(&l)).text_color(l.ink).shadow(crate::finish::seated(shadow(0.18, 12.0, 4.0)))
        .child(div().rounded(px(CORNER)).overflow_hidden().border_1().border_color(l.ink.opacity(0.11)).flex().flex_col().child(inside)
            .children(foot.map(|(tall, foot)| div().w_full().h(px(tall)).flex_none().border_t_1().border_color(l.ink.opacity(0.08)).p(px(PAD)).child(foot))))
}
const CORNER: f32 = 14.0;

#[cfg(test)]
mod tests {
    use super::{AIR, HEAD, LEAST, PAD, ROW, Seat, WIDE, plan, reach, seat};
    #[test]
    fn a_group_says_its_name_over_its_first_row() {
        let (tops, all) = plan(&[Some("a".into()), None, Some("b".into())]);
        assert_eq!(tops, [PAD + HEAD, PAD + HEAD + ROW, PAD + 2.0 * HEAD + 2.0 * ROW]);
        assert_eq!(all, 2.0 * PAD + 2.0 * HEAD + 3.0 * ROW);
        assert_eq!(plan(&[]), (vec![], 2.0 * PAD));
    }
    #[test]
    fn a_row_comes_into_sight_moving_the_least() {
        let (tops, _) = plan(&[Some("a".into()), None, None, None, None, None]);
        let room = HEAD + 3.0 * ROW;
        assert_eq!(reach(&tops, 1, 0.0, room), 0.0, "already whole");
        assert_eq!(reach(&tops, 5, 0.0, room), tops[5] + ROW + PAD - room);
        assert_eq!(reach(&tops, 0, 90.0, room), 0.0, "with the name of its group");
    }
    #[test]
    fn it_goes_under_the_word_when_there_is_room_and_over_it_when_not() {
        let field = (100.0, 300.0, 600.0, 80.0);
        assert_eq!(seat((110.0, 310.0, 20.0), field, 900.0, 300.0), (Seat::Under(10.0, 30.0 + AIR), 300.0));
        let (place, tall) = seat((110.0, 810.0, 20.0), (100.0, 800.0, 600.0, 40.0), 860.0, 300.0);
        assert_eq!((place, tall), (Seat::Over(10.0, 30.0 + AIR), 300.0));
        // By the right edge it stays whole over the field, and with half the room it gives up some rows.
        assert_eq!(seat((690.0, 310.0, 20.0), field, 900.0, 300.0).0, Seat::Under(600.0 - WIDE, 30.0 + AIR));
        let (place, tall) = seat((110.0, 310.0, 20.0), field, 330.0 + LEAST + 2.0 * AIR, 400.0);
        assert!(matches!(place, Seat::Under(..)) && tall == LEAST);
    }
}
