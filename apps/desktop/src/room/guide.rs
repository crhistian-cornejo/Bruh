//! The guide of a long conversation, at its right edge: a line for each message of the user, the one being read lit. Under the
//! pointer the lines swell around it and a card comes out with what was asked, as tall as that takes, that slides with the pointer or the
//! scroll; a click goes there. From the outline of Monocode.
use super::*;
use crate::{feel::{follow, smooth, snappy}, look::{floating, shadow}};

/// Fewer than this are seen at a glance.
const LEAST: usize = 2;
/// How tall all the lines may be, and how far apart they go: with more than fit, only a stretch of them is seen.
const TALL: f32 = 340.0;
const APART: (f32, f32) = (6.0, 10.0);
/// A line at rest and swollen, and how many lines the swell takes.
const LINE: (f32, f32) = (10.0, 28.0);
const SWELL: f32 = 1.9;
/// The card: its width, how far apart its rows go and how many are seen. With more than that they slide, and it is never taller.
const WHEEL: f32 = 320.0;
const ROW: f32 = 36.0;
const SEEN: usize = 7;
/// What a row leaves free to the next one, so that no two of them touch.
const GAP: f32 = 4.0;
/// Each message is one line, cut where it ends; the one in hand opens up to these, and the rest make room.
const LINES: usize = 3;
const LEADING: f32 = 16.0;

/// Where the pointer is in it.
#[derive(Default)]
struct Hand { at: usize, over_lines: bool, over_wheel: bool, /* The line it hangs from, which the scroll does not move. */ hung: usize, /* The row of the card under the pointer: it takes the light and the card stays. */ row: Option<usize>, /* The first line seen while it is open. */ first: Option<usize>, rolled: f32 }
impl Hand { fn open(&self) -> bool { self.over_lines || self.over_wheel } }

/// How far apart the lines are and how many of them fit.
fn spread(count: usize) -> (f32, usize) { let step = (TALL / count as f32).clamp(APART.0, APART.1); (step, ((TALL / step) as usize).min(count)) }
/// The first line seen: `at` stays in sight, with some around it.
fn first(at: usize, before: Option<usize>, count: usize, fit: usize) -> usize {
    let most = count - fit;
    let Some(before) = before else { return at.saturating_sub(fit / 2).min(most) };
    let near = 3.min(fit / 3);
    before.clamp((at + near + 1).saturating_sub(fit), at.saturating_sub(near)).min(most)
}
/// How much a line `away` from the pointer swells, from 0 to 1.
fn swell(away: f32) -> f32 { (-(away / SWELL).powi(2)).exp() }
/// Which row is in the middle of the card with `turned` in hand: near an end of the list the card stays full and the light walks.
fn middle(turned: f32, count: usize) -> f32 {
    let half = (SEEN.min(count) - 1) as f32 / 2.0;
    turned.clamp(half, (count - 1) as f32 - half)
}
/// How strong the row `n` is: whole inside, faint at an end past which there are more, and nothing outside.
fn strength(n: usize, middle: f32, count: usize) -> f32 {
    let (away, half) = (n as f32 - middle, (SEEN.min(count) - 1) as f32 / 2.0);
    let more = if away < 0.0 { middle - half } else { (count - 1) as f32 - half - middle };
    let edge = (away.abs() - (half - 1.0)).clamp(0.0, 1.0) * more.clamp(0.0, 1.0);
    (1.0 - 0.55 * edge) * (1.0 - (away.abs() - half).clamp(0.0, 1.0))
}
/// How tall the card is: what its rows take.
fn height(count: usize) -> f32 { count.min(SEEN) as f32 * ROW + 14.0 }
/// The message being read: the last of theirs that starts at or above the top of what is seen; at the end, the last one.
fn reading(all: &[usize], top: usize, end: bool) -> usize { if end { all.len() - 1 } else { all.iter().rposition(|at| *at <= top).unwrap_or(0) } }
/// How many lines a message this wide takes when it is opened.
fn folds(wide: f32, room: f32) -> usize { ((wide / room * 1.04).ceil() as usize).clamp(1, LINES) }
/// Which messages are of the user, without the ones that only said what was touched in a card.
pub(crate) fn asked(items: &[Item]) -> Vec<usize> { items.iter().enumerate().filter(|(at, i)| i.mine && !bruh_core::ui::touched(items, *at)).map(|(at, _)| at).collect() }
/// What was asked, in one breath.
pub(crate) fn brief(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= 150 { flat } else { flat.chars().take(149).collect::<String>().trim_end().to_owned() + "…" }
}

impl Room {
    pub(super) fn guide(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let chat = self.chat.clone()?;
        let all = self.desk.read(|s| s.chat(&chat).map(|c| asked(&c.items)))?;
        if all.len() < LEAST { return None; }
        let here = reading(&all, self.list.logical_scroll_top().item_ix, self.list.is_following_tail());
        let said = |n: usize| self.desk.read(|s| s.chat(&chat).and_then(|c| c.items.get(all[n])).map(|i| brief(&i.text))).unwrap_or_default();
        let to = all.clone();
        self.guide_of(&chat, (all.len(), here), &said, Rc::new(move |room, n, cx| room.go_to(to[n], cx)), window, cx)
    }
    /// The same for any list of messages: how many are of the user and which one is being read, what each says, and the way to it.
    pub(crate) fn guide_of(&self, chat: &str, (count, here): (usize, usize), words: &dyn Fn(usize) -> String, go: Rc<dyn Fn(&mut Room, usize, &mut Context<Room>)>, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if count < LEAST { return None; }
        let hand = window.use_keyed_state(ElementId::Name(format!("guide {chat}").into()), cx, |_, _| Hand::default());
        let (open, at, hung, before, lit) = { let h = hand.read(cx); (h.open(), h.at, h.hung, h.first, h.row.unwrap_or(h.at)) };
        let out = follow("guide out", if open { 1.0 } else { 0.0 }, smooth(if open { 0.24 } else { 0.18 }), window, cx).clamp(0.0, 1.0);
        let turned = follow("guide turn", at as f32, snappy(0.28), window, cx);
        let glow = follow("guide lit", lit as f32, snappy(0.28), window, cx);
        // Only the words that are seen in the wheel are copied.
        let mid = middle(turned, count);
        let seen = if out > 0.0 { ((mid - 4.0).ceil().max(0.0) as usize)..((mid + 4.0).floor().max(0.0) as usize + 1).min(count) } else { 0..0 };
        let said: Vec<(usize, String)> = seen.map(|n| (n, words(n))).collect();
        let l = Look::of(cx);
        let (step, fit) = spread(count);
        let start = first(if open { at.min(count - 1) } else { here }, before.filter(|_| open), count, fit);
        if open && before != Some(start) { hand.update(cx, |h, _| h.first = Some(start)); }
        let slid = follow("guide first", start as f32, smooth(0.24), window, cx);
        let lines = ((slid - 1.0).max(0.0) as usize..(slid.max(0.0) as usize + fit + 2).min(count)).map(|n| {
            let y = (n as f32 - slid) * step;
            // Where there are more, the last ones fade.
            let (up, down) = (if slid > 0.5 { (y / step + 0.6) / 4.0 } else { 1.0 }, if slid + (fit as f32) < count as f32 - 0.5 { (fit as f32 - y / step - 0.4) / 4.0 } else { 1.0 });
            let near = swell(n as f32 - glow) * out;
            let strong = if n == here { 0.9 } else { 0.2 + 0.5 * near };
            let (wide, go, over) = (LINE.0 + (LINE.1 - LINE.0) * near, go.clone(), hand.clone());
            div().id(("guide", n)).absolute().right_0().top(px(y)).w(px(if open { LINE.1 + 12.0 } else { 16.0 })).h(px(step)).flex().items_center().justify_end().cursor_pointer().opacity(up.min(down).clamp(0.0, 1.0))
                .child(div().w(px(wide)).h(px(2.0)).rounded_full().bg(l.ink.opacity(strong)))
                .on_hover(move |on, _, cx| if *on { over.update(cx, |h, cx| { (h.at, h.hung, h.row) = (n, n, None); cx.notify() }) })
                .on_click(cx.listener(move |room, _, _, cx| go(room, n, cx)))
        }).collect::<Vec<_>>();
        let tall = step * fit as f32;
        // At rest it only takes the margin, so that the bubbles beside it are still theirs to touch.
        let broad = if open { LINE.1 + 12.0 } else { 16.0 };
        let (over, rolls) = (hand.clone(), hand.clone());
        let roll = move |e: &ScrollEvent, _: &mut Window, cx: &mut App| {
            cx.stop_propagation();
            rolls.update(cx, |h, cx| {
                h.rolled -= f32::from(e.delta.pixel_delta(px(ROW)).y);
                let steps = (h.rolled / (ROW * 0.6)).trunc();
                h.rolled -= steps * ROW * 0.6;
                let to = (h.at as f32 + steps).clamp(0.0, count as f32 - 1.0) as usize;
                if to != h.at || h.row.is_some() { (h.at, h.row) = (to, None); cx.notify(); }
            });
        };
        let wheel = (out > 0.001).then(|| {
            let high = height(count);
            // Beside the line it comes from, whole inside the conversation.
            let room = ((f32::from(window.viewport_size().height) - 210.0) / 2.0 - high / 2.0).max(0.0);
            let hang = follow("guide hang", (((hung as f32 - start as f32) + 0.5) * step - tall / 2.0).clamp(-room, room), snappy(0.28), window, cx);
            let over = hand.clone();
            let mid = middle(turned, count);
            let wide = WHEEL - 6.0 - 2.0 * 8.0 - 2.0 * 10.0;
            // The one in hand opens downwards and closes the one that was open: the row under the pointer stays under it.
            let mut down = 0.0;
            let (mut light, mut tallest) = ((0.0, ROW - GAP), 0.0f32);
            let rows = said.into_iter().map(|(n, said)| {
                let said: SharedString = if said.is_empty() { t!("Un archivo").into() } else { said.into() };
                let free = wide - if n == here { 13.0 } else { 0.0 };
                let run = TextRun { len: said.len(), font: window.text_style().font(), color: l.ink, background_color: None, underline: None, strikethrough: None };
                let need = folds(f32::from(window.text_system().shape_line(said.clone(), px(12.5), &[run], None).width), free);
                let more = (need - 1) as f32 * LEADING;
                let open = follow(ElementId::Name(format!("guide open {n}").into()), if n == lit { more } else { 0.0 }, smooth(0.22), window, cx);
                let (top, strong) = (high / 2.0 + (n as f32 - mid) * ROW - (ROW - GAP) / 2.0 + down, strength(n, mid, count));
                if n == lit { light = (top, ROW - GAP + more); tallest = more; }
                down += open;
                let (go, on, over) = (go.clone(), (1.0 - (n as f32 - glow).abs()).max(0.0), hand.clone());
                div().id(("guide row", n)).absolute().left(px(8.0)).right(px(8.0)).top(px(top)).h(px(ROW - GAP + open)).px(px(10.0)).pt(px((ROW - GAP - LEADING) / 2.0)).flex().items_start().gap(px(8.0)).overflow_hidden().rounded(px(10.0)).cursor_pointer().opacity(strong)
                    .child(div().flex_1().min_w_0().text_size(px(12.5)).line_height(px(LEADING)).text_color(l.ink.opacity(0.62 + 0.38 * on)).map(|d| if open > 0.5 { d.line_clamp(need).text_ellipsis() } else { d.truncate() }).child(said))
                    .when(n == here, |d| d.child(div().mt(px((LEADING - 5.0) / 2.0)).size(px(5.0)).flex_none().rounded_full().bg(l.ink.opacity(0.75))))
                    .on_hover(move |on, _, cx| if *on { over.update(cx, |h, cx| if h.row != Some(n) { h.row = Some(n); cx.notify() }) })
                    .on_click(cx.listener(move |room, _, _, cx| go(room, n, cx)))
            }).collect::<Vec<_>>();
            // One light for all of them, that goes from one to the next.
            let light = (follow("guide light", light.0, snappy(0.24), window, cx), follow("guide light tall", light.1, smooth(0.22), window, cx));
            let more = follow("guide more", tallest, smooth(0.22), window, cx);
            let light = div().absolute().left(px(8.0)).right(px(8.0)).top(px(light.0)).h(px(light.1)).rounded(px(10.0)).bg(l.ink.opacity(0.09));
            deferred(div().id("guide-wheel").occlude().absolute().right(px(LINE.1 + 12.0)).top(px(tall / 2.0 - high / 2.0 + hang)).w(px(WHEEL)).pr(px(6.0)).opacity(out)
                .on_hover(move |on, _, cx| over.update(cx, |h, cx| { h.over_wheel = *on; if !on { h.row = None; } if !h.open() { h.first = None; } cx.notify() }))
                .on_scroll(roll.clone())
                .child(floating(&l, 18.0, 0.1).relative().left(px((1.0 - out) * 14.0)).w_full().h(px(high + more)).overflow_hidden().shadow(vec![shadow(0.2, 22.0, 6.0)]).child(light).children(rows))).with_priority(2)
        });
        Some(div().absolute().right(px(3.0)).top_0().bottom_0().flex().flex_col().justify_center()
            .child(div().id("guide-lines").relative().w(px(broad)).h(px(tall))
                .on_hover(move |on, _, cx| over.update(cx, |h, cx| { h.over_lines = *on; if !h.open() { h.first = None; } cx.notify() }))
                .on_scroll(roll.clone())
                .children(lines).children(wheel))
            .into_any_element())
    }
    /// To one message of the conversation, which stays at the top.
    pub(crate) fn go_to(&mut self, at: usize, cx: &mut Context<Self>) {
        self.parts.speech.down = None;
        self.list.set_follow_mode(FollowMode::Normal);
        self.list.scroll_to(ListOffset { item_ix: at, offset_in_item: px(-14.0) });
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{APART, LINES, ROW, SEEN, brief, folds, first, height, middle, reading, spread, strength, swell};
    #[test]
    fn the_card_is_as_tall_as_what_it_holds() {
        for count in 2..=SEEN {
            assert_eq!(height(count), count as f32 * ROW + 14.0);
            for at in 0..count { assert_eq!((middle(at as f32, count), strength(at, middle(0.0, count), count)), ((count - 1) as f32 / 2.0, 1.0)); }
        }
        // More of them never make it taller, nor leave a hole at an end.
        assert_eq!((height(8), height(400)), (height(SEEN), height(SEEN)));
        assert_eq!((middle(0.0, 20), middle(9.0, 20), middle(19.0, 20)), (3.0, 9.0, 16.0));
        assert_eq!((strength(0, 3.0, 20), strength(6, 3.0, 20) < 0.5, strength(7, 3.0, 20)), (1.0, true, 0.0));
    }
    #[test]
    fn knows_which_message_is_being_read() {
        let mine = [0, 4, 9];
        assert_eq!((reading(&mine, 0, false), reading(&mine, 5, false), reading(&mine, 20, false), reading(&mine, 0, true)), (0, 1, 2, 2));
    }
    #[test]
    fn a_long_message_is_cut() {
        assert_eq!(brief("uno\n\n  dos "), "uno dos");
        assert_eq!(brief(&"á".repeat(400)).chars().count(), 150);
    }
    #[test]
    fn the_one_in_hand_opens_as_much_as_it_needs() {
        assert_eq!([0.0, 100.0, 278.0, 300.0, 700.0, 5000.0].map(|w| folds(w, 300.0)), [1, 1, 1, 2, 3, LINES]);
    }
    #[test]
    fn many_lines_show_a_stretch_with_the_one_in_hand_inside() {
        assert_eq!(spread(3), (APART.1, 3));
        let (step, fit) = spread(400);
        assert!(step == APART.0 && fit < 60);
        assert_eq!((first(0, None, 400, fit), first(399, None, 400, fit)), (0, 400 - fit));
        // It only moves when the one in hand gets near an end.
        assert_eq!(first(120, Some(100), 400, fit), 100);
        for at in 0..400 { let from = first(at, Some(100), 400, fit); assert!((from..from + fit).contains(&at)); }
        for at in 0..3 { assert_eq!(first(at, Some(0), 3, 3), 0); }
    }
    #[test]
    fn the_swell_stays_near_the_pointer() { assert!(swell(0.0) == 1.0 && swell(6.0) < 0.001); }
}
