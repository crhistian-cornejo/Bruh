//! «Tema» of the menu of the user: the cards of the gallery in small, a few rows in sight and the rest fading at the edges.
use super::{Backdrop, Kept, choose, hsla, place, ringed_in, name_under, wash};
use crate::{look::{Look, corner, glyph, text}, room::{Room, settings::Page}, typing::menu::{self, Heard, Inside, PAD, Panel}};
use gpui::{prelude::*, *};

const ACROSS: usize = 3;
/// A card with its ring and its name, and the air to the next row.
const FACE: f32 = 44.0;
const STEP: f32 = FACE + 6.0 + 3.0 + 14.0 + 7.0;
const AIR: f32 = 5.0;
/// Three rows and the top of the next one: that it is cut says that there are more.
const SEEN: f32 = STEP * 3.0 + AIR + 38.0;
const FOOT: f32 = 30.0;

/// The ground of a theme with what is written over it and its accent, as it is shown everywhere it is chosen.
pub(super) fn face(backdrop: Backdrop, dark: bool, tall: f32, pad: f32, letters: f32, dot: f32) -> Div {
    let ink = match backdrop {
        Backdrop::Theme(i) => hsla(place::THEMES[i].tones(dark).text()),
        _ => if dark { white() } else { black() },
    };
    div().w_full().h(px(tall)).px(px(pad)).flex().items_center().rounded(crate::look::corner::ROW).bg(wash(backdrop, dark))
        .child(div().text_size(px(letters)).font_weight(FontWeight::MEDIUM).text_color(ink).child("Aa"))
        .child(div().flex_1()).child(div().size(px(dot)).flex_none().rounded_full().bg(hsla(backdrop.light(dark))))
}
/// The one that is chosen, as small as the icon of a row.
pub fn seal(cx: &App) -> AnyElement {
    let Some(k) = cx.try_global::<Kept>() else { return div().into_any_element() };
    div().size(px(16.0)).flex_none().rounded(px(4.5)).bg(wash(k.choice.backdrop, k.dark)).border(px(0.5)).border_color(Look::of(cx).ink.opacity(0.2))
        .flex().items_center().justify_center().child(div().size(px(6.0)).rounded_full().bg(hsla(k.choice.backdrop.light(k.dark)))).into_any_element()
}

/// The last place of the keyboard is the row of the foot.
pub struct Themes { room: WeakEntity<Room>, all: Vec<Backdrop>, spot: Option<usize>, scroll: ScrollHandle, focus: FocusHandle }
impl Themes {
    pub fn open(room: &WeakEntity<Room>, cx: &mut App) -> Panel {
        let (room, all) = (room.clone(), place::colours().collect::<Vec<_>>());
        let themes = cx.new(|cx| Themes { room, all, spot: None, scroll: ScrollHandle::new(), focus: cx.focus_handle() });
        // It opens where the chosen one is, with the row before it in sight.
        themes.update(cx, |t, cx| if let Some(at) = t.chosen(cx) { t.scroll.set_offset(point(px(0.0), px(-settled(at, t.all.len())))); });
        Panel::new(themes, cx)
    }
    fn chosen(&self, cx: &App) -> Option<usize> { let now = cx.try_global::<Kept>()?.choice.backdrop; self.all.iter().position(|b| *b == now) }
    /// The menu stays: one tries several before keeping one.
    fn take(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(to) = self.all.get(at).copied() else { return self.more(window, cx) };
        if self.chosen(cx) != Some(at) { crate::typing::touch::align(); choose(true, window, cx, |c| c.backdrop = to); }
    }
    fn more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let room = self.room.clone();
        menu::close(cx);
        window.defer(cx, move |window, cx| { let _ = room.update(cx, |room, cx| room.configure(Some(Page::Look), window, cx)); });
    }
    fn go(&mut self, to: usize, cx: &mut Context<Self>) {
        self.spot = Some(to);
        if to < self.all.len() {
            let top = (to / ACROSS) as f32 * STEP;
            let now = f32::from(-self.scroll.offset().y);
            let next = now.min(top).max(top + STEP + AIR * 2.0 + 24.0 - SEEN);
            self.scroll.set_offset(point(px(0.0), px(-next.clamp(0.0, most(self.all.len())))));
        }
        cx.notify();
    }
}
fn most(many: usize) -> f32 { (many.div_ceil(ACROSS) as f32 * STEP + AIR * 2.0 - SEEN).max(0.0) }
/// How far down the list is opened for that one to be seen.
fn settled(at: usize, many: usize) -> f32 { ((at / ACROSS) as f32 * STEP - STEP).clamp(0.0, most(many)) }
/// Where an arrow goes: by rows up and down, and from the last one to the foot.
fn step(from: usize, key: &str, many: usize) -> Option<usize> {
    match key {
        "down" if from >= many => None,
        "down" => Some(if from / ACROSS == (many - 1) / ACROSS { many } else { (from + ACROSS).min(many - 1) }),
        "up" if from >= many => Some(many - 1),
        "up" => from.checked_sub(ACROSS),
        "right" if from < many => Some(from + 1),
        "left" if from % ACROSS != 0 || from >= many => Some(from - 1),
        _ => None,
    }
}
impl Focusable for Themes { fn focus_handle(&self, _: &App) -> FocusHandle { self.focus.clone() } }
impl Inside for Themes {
    const WIDE: f32 = 284.0;
    fn tall(&self, _: &App) -> f32 { SEEN + 1.0 + PAD * 2.0 + FOOT }
    fn held(&self, _: &App) -> bool { false }
    fn key(&mut self, stroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> Heard {
        let m = &stroke.modifiers;
        if m.platform || m.control || m.alt { return Heard::Pass; }
        let from = self.spot.or_else(|| self.chosen(cx)).unwrap_or(0);
        match stroke.key.as_str() {
            "escape" => return Heard::Back,
            "left" if from % ACROSS == 0 && from < self.all.len() => return Heard::Back,
            "enter" | "space" => self.take(from, window, cx),
            "tab" => { let many = self.all.len() + 1; self.go(if m.shift { (from + many - 1) % many } else { (from + 1) % many }, cx) }
            key @ ("up" | "down" | "left" | "right") => if let Some(to) = step(from, key, self.all.len()) { self.go(to, cx) },
            _ => return Heard::Pass,
        }
        Heard::Kept
    }
}
impl Render for Themes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (l, dark, chosen, many) = (Look::of(cx), cx.try_global::<Kept>().is_some_and(|k| k.dark), self.chosen(cx), self.all.len());
        let mut grid = div().w_full().px(px(8.0)).py(px(AIR)).flex().flex_col();
        for (n, line) in self.all.chunks(ACROSS).enumerate() {
            let cells = (0..ACROSS).map(|i| {
                let (at, cell) = (n * ACROSS + i, div().flex_1().min_w_0());
                let Some(&to) = line.get(i) else { return cell.into_any_element() };
                let on = chosen == Some(at);
                cell.id(to.key()).aria_label(to.title()).aria_selected(on).cursor_pointer().flex().flex_col().gap(px(3.0)).rounded(px(11.0))
                    .when(self.spot == Some(at), |d| d.bg(l.ink.opacity(0.10)))
                    .child(ringed_in(hsla(to.light(dark)), to.key().into(), on, 11.0, 1.0, face(to, dark, FACE, 10.0, 16.0, 10.0), cx))
                    .child(name_under(to.title(), on, cx).px(px(2.0)))
                    .on_click(cx.listener(move |t, _, window, cx| { t.spot = None; t.take(at, window, cx) })).into_any_element()
            });
            grid = grid.child(div().w_full().h(px(STEP)).flex_none().flex().items_start().gap(px(5.0)).children(cells));
        }
        let list = div().id("themes-list").size_full().overflow_y_scroll().track_scroll(&self.scroll).child(grid);
        let scroll = self.scroll.clone();
        let list = crate::frost::fade_edges(list, move |_| {
            let at = f32::from(-scroll.offset().y);
            (px(if at > 2.0 { 22.0 } else { 0.0 }), px(if f32::from(scroll.max_offset().y) - at > 2.0 { 34.0 } else { 0.0 }))
        });
        div().size_full().flex().flex_col()
            .child(div().h(px(SEEN)).flex_none().child(list.size_full()))
            .child(div().h(px(1.0)).mx(px(12.0)).flex_none().bg(l.ink.opacity(0.09)))
            .child(div().p(px(PAD)).child(div().id("themes-more").h(px(FOOT)).px(px(7.0)).flex().items_center().gap(px(8.0)).rounded(corner::ROW).cursor_pointer()
                .when(self.spot == Some(many), |d| d.bg(l.ink.opacity(0.10))).hover(move |s| s.bg(l.ink.opacity(0.10)))
                .child(glyph("image", 18.0, l.ink)).child(div().text_size(text::BODY).child(t!("Más fondos…")))
                .on_click(cx.listener(|t, _, window, cx| t.more(window, cx)))))
    }
}

#[cfg(test)]
mod tests {
    use super::{ACROSS, SEEN, STEP, most, settled, step};
    #[test]
    fn the_arrows_reach_every_theme_and_the_foot() {
        let many = super::place::colours().count();
        let walk = |key| { let (mut at, mut seen) = (0, 0); while let Some(next) = step(at, key, many) { at = next; seen += 1; assert!(seen < 99); } at };
        assert_eq!((walk("right"), walk("down")), (many, many));
        assert!(step(many, "up", many) == Some(many - 1) && step(0, "left", many).is_none() && step(ACROSS, "up", many) == Some(0));
    }
    #[test]
    fn it_opens_with_the_chosen_one_in_sight_and_more_to_come() {
        let many = super::place::colours().count();
        assert!(many.div_ceil(ACROSS) as f32 * STEP > SEEN * 2.0);
        for at in 0..many {
            let (top, from) = ((at / ACROSS) as f32 * STEP, settled(at, many));
            assert!(top >= from && top + STEP <= from + SEEN && from <= most(many), "{at}");
        }
    }
}
