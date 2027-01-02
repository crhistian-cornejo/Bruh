//! How the steps that go up are drawn, where `belt` says.
use super::{Belt, FIT, HEAD, Item, Line, Mode, ROW, SEEN, SITE, TOP, pop};
use crate::{cards::Slide, feel::{ease_out, mix, tap}, frost, look::*, room::Room, speech::{brand, fading, rows::{Row, Tone, What}, sights::{self, CARD, FLIGHT, Face, THUMB}, steps::{chevron, greys}, swap::swap, webs as seen, words::MONO}};
use bruh_core::webs::host;
use gpui::{prelude::*, *};
use std::{rc::Rc, time::Instant};

/// The names of the pages being read: where each one is and how wide.
pub(in crate::speech) struct Hung { pub tall: f32, pub spots: Vec<(f32, f32)>, pub pages: Vec<(f32, f32, f32, SharedString)> }
/// What goes under the line of some work, and what flies over both to the pile.
pub(in crate::speech) struct Drawn { pub stack: AnyElement, pub over: Vec<AnyElement> }

/// Where what hangs from a step begins: under its name, past its icon.
const FROM: f32 = 30.0;
fn wide_of(text: &SharedString, size: f32, window: &Window) -> f32 {
    let run = TextRun { len: text.len(), font: window.text_style().font(), color: black(), background_color: None, underline: None, strikethrough: None };
    f32::from(window.text_system().shape_line(text.clone(), px(size), &[run], None).width).ceil()
}
/// What hangs from a step that looks in the internet, in a chat this wide: the sites it found in a row, or the pages it reads.
pub(in crate::speech) fn hangs(row: &Row, sites: &[String], wide: f32, window: &Window) -> Hung {
    if sites.is_empty() && row.what != What::Web { return Hung { tall: 0.0, spots: vec![], pages: vec![] }; }
    if row.what == What::Web {
        let from = FROM + wide_of(&t!("Webs").into(), 12.0, window) + 8.0;
        return Hung { tall: 24.0, spots: (0..sites.len()).map(|n| (from + n as f32 * super::NEXT.0, 3.0)).collect(), pages: vec![] };
    }
    let names: Vec<(SharedString, f32)> = sites.iter().map(|s| { let name: SharedString = host(s).to_owned().into(); let w = 27.0 + wide_of(&name, 11.5, window) + 9.0; (name, w) }).collect();
    let (spots, tall) = wrapped(&names.iter().map(|n| n.1).collect::<Vec<_>>(), if wide > 0.0 { wide } else { 600.0 });
    Hung { tall, pages: names.into_iter().zip(&spots).map(|((name, w), (x, y))| (*x, *y, w, name)).collect(), spots: spots.iter().map(|(x, y)| (x + 6.0, y + 5.0)).collect() }
}
/// One beside the other while they fit, and then in another line. Their places and how tall it all is.
fn wrapped(all: &[f32], wide: f32) -> (Vec<(f32, f32)>, f32) {
    let (mut x, mut y) = (FROM, 3.0);
    let spots = all.iter().map(|w| { if x > FROM && x + w > wide { (x, y) = (FROM, y + 29.0); } let at = (x, y); x += w + 5.0; at }).collect();
    (spots, y + 27.0)
}

impl Room {
    /// `key` names this work among all, and `slides` are the pictures of the whole answer.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::speech) fn belt_drawn(&mut self, belt: &mut Belt, key: &str, rows: &[Row], items: &[Item], hung: &[Hung], (listed, hidden): (Vec<usize>, usize), slides: &Rc<Vec<Slide>>, window: &mut Window, cx: &mut Context<Self>) -> Drawn {
        let (l, now, mode) = (Look::of(cx), Instant::now(), belt.mode);
        let (name_tone, meta_tone) = greys(&l);
        let full = items.iter().filter(|i| !i.quiet && belt.born.get(&i.id).is_some_and(|b| *b <= now)).count().min(SEEN);
        let below = TOP + full as f32 * ROW + 1.0;
        let mut all: Vec<AnyElement> = vec![];
        let card = belt.card.value();
        if card > 0.01 { all.push(div().absolute().top(px(4.0)).bottom(px(4.0)).left_0().right_0().rounded(px(12.0)).border_1().border_color(l.ink.opacity(0.11)).bg(l.ink.opacity(0.02)).opacity(card).into_any_element()); }
        if hidden > 0 && card > 0.01 {
            let more = key.to_owned();
            let words = if hidden == 1 { t!("Ver 1 paso anterior").to_owned() } else { tf!("Ver {hidden} pasos anteriores", hidden = hidden) };
            all.push(tap(SharedString::from(format!("more {key}")), move |_, _, _| div().w_full().h(px(26.0)).px(px(10.0)).flex().items_center().text_size(px(11.5)).text_color(meta_tone).child(words)).absolute().top(px(TOP + 3.0)).left_0().right_0().h(px(26.0)).opacity(card)
                .on_click(cx.listener(move |room, _, _, cx| { room.parts.speech.full.insert(more.clone()); room.remeasure(); cx.notify(); })).into_any_element());
        }
        let mut leaves = false;
        for &i in &listed {
            let (row, item) = (&rows[i], &items[i]);
            // The changes are counted as they are written, all the ones of its file.
            let counted = ((row.what == What::Edit || row.what == What::Run && super::super::rows::code(row.steps[0]).is_some_and(|c| c.changes())) && mode != Mode::Open && !row.failed()).then(|| belt.code.count(row, mode == Mode::Live)).flatten();
            let Some(line) = belt.lines.get(&item.id) else { continue };
            let (light, y) = (line.light.value(), line.y.value());
            leaves |= mode == Mode::Live && y < -0.5 && light > 0.01;
            if light <= 0.01 { continue; }
            let found = belt.found(&item.id, now);
            let (haze, tall, gap, inside) = (line.haze.value(), line.tall.clone(), line.gap.clone(), line.inside.value());
            let small = line.slot.value();
            let id = format!("{key}/{}", item.id);
            let opens = mode == Mode::Open && opens(row);
            let meta: Vec<(String, Option<Hsla>)> = row.meta(if found == item.sites.len() { row.steps.iter().map(|s| s.webs.len()).sum() } else { found }).into_iter().map(|(w, tone)| (w, Some(match tone { Tone::Plain => meta_tone, Tone::Good => l.good, Tone::Bad => l.bad }))).collect();
            let took = (belt.timed && mode == Mode::Open).then(|| super::super::said::spent(&row.steps)).flatten();
            // It is at the end of the row already.
            let meta = if took.is_some() && row.meta_is_time() { vec![] } else { meta };
            // The number of what it finds goes up without taking the place of itself.
            let mark = if row.what == What::Web && found > 0 { "found".to_owned() } else { meta.iter().map(|m| m.0.as_str()).collect::<Vec<_>>().join(" ") };
            let sited = line.up.value() * if item.sites.is_empty() { 0.0 } else { 1.0 };
            let room = (item.sites.len().min(FIT) as f32 - 1.0) * super::NEXT.1 + SITE.1;
            let (mark, meta) = match counted {
                Some((more, less)) => ("counted".to_owned(), [(more, "+", crate::coding::inks(&l).0), (less, "−", crate::coding::inks(&l).1)].into_iter().filter(|p| p.0 > 0).map(|(n, sign, tone)| (format!("{sign}{n}"), Some(tone))).collect()),
                None => (mark, meta),
            };
            // A command only says what it is for: which file it changed goes with its count.
            let (mark, meta) = match row.touched().filter(|_| !row.failed()) { Some(file) => (format!("{file} {mark}"), std::iter::once((file, Some(name_tone))).chain(meta).collect()), None => (mark, meta) };
            let mini = line.mini.value();
            let chip = div().id(SharedString::from(format!("row {id}"))).relative().min_w_0().h(px(28.0)).pl(px(8.0)).pr(px(11.0)).rounded(crate::look::corner::ROW).flex().items_center().gap(px(7.0)).bg(l.ink.opacity(0.065 * line.lit.value())).text_size(px(13.0)).line_height(px(18.0)).text_color(name_tone)
                .child(div().flex_none().w(px(mix(16.0, THUMB.0, small))).h(px(18.0)).flex().items_center().opacity(1.0 - small).child(match row.file() { Some(path) => brand::badge(&path, 15.0, cx), None => glyph(row.icon(), 16.0, name_tone).into_any_element() }))
                .child(div().min_w_0().flex().when(row.typed(), |d| d.font_family(MONO).text_size(px(12.0))).child(fading(row.name()).haze(haze)))
                // Where its sites go. It is measured, as a long name gives way to them.
                .when(!item.sites.is_empty(), |d| d.child(div().flex_none().h(px(14.0)).w(px(room * sited)).ml(px(-7.0 * (1.0 - sited))).child(canvas({ let base = belt.base.clone(); move |b, _, _| gap.set(f32::from(b.origin.x - base.get().x) + 7.0 * (1.0 - sited)) }, |_, _, _, _| {}).size_full())))
                .when(mini > 0.0, |d| d.child(div().flex_none().h(px(14.0)).w(px(super::code::WIDE * mini)).ml(px(-7.0 * (1.0 - mini))).child(canvas({ let (base, gap) = (belt.base.clone(), line.gap.clone()); move |b, _, _| gap.set(f32::from(b.origin.x - base.get().x) + 7.0 * (1.0 - mini)) }, |_, _, _, _| {}).size_full())))
                .child(swap(format!("meta {id}"), mark, meta).sized(12.0, FontWeight::NORMAL).air(7.0).haze(haze))
                .when(opens, |d| d.child(chevron(format!("r{id}"), inside > 0.5, 10.0, meta_tone, -90.0, 0.0)));
            let (toggle, owner) = (id.clone(), belt.by.clone());
            let chip = if opens { chip.cursor_pointer().hover(|s| s.bg(l.ink.opacity(0.065))).on_click(cx.listener(move |room, _, _, cx| {
                let s = &mut room.parts.speech;
                if !s.opened.remove(&toggle) { s.opened.insert(toggle.clone()); }
                s.by_hand();
                room.hold_still(&owner);
                room.grown();
                cx.notify();
            })).into_any_element() } else { chip.into_any_element() };
            // What it did, whole, under its row.
            let body = (inside > 0.001 && row.what != What::Look).then(|| {
                let what = self.row_inside(&id, row, window, cx);
                let measure = canvas(move |b, window, _| { let h = f32::from(b.size.height); if (tall.get() - h).abs() > 0.5 { tall.set(h); window.on_next_frame(|window, _| window.refresh()); } }, |_, _, _, _| {}).absolute().inset_0();
                div().absolute().top(px(35.0)).left(px(6.0)).right(px(6.0)).h(px(belt.lines[&item.id].tall.get() * inside)).overflow_hidden().opacity(inside).child(div().relative().w_full().child(what).child(measure))
            });
            all.push(div().absolute().top(px(TOP + y)).left_0().right_0().h(px(ROW)).py(px(1.0)).opacity(light).flex().items_center().child(chip)
                .children(took.map(|t| div().flex_none().ml_auto().pl(px(10.0)).pr(px(11.0)).h(px(28.0)).flex().items_center().text_size(px(12.0)).text_color(meta_tone).font_features(crate::cards::tabular()).opacity(card).child(t)))
                .children(body).into_any_element());
        }
        // What hangs from the one in front.
        for &i in &listed {
            let Some(line) = belt.lines.get(&items[i].id) else { continue };
            let here = line.here.value();
            if here <= 0.01 || hung[i].tall <= 0.0 { continue; }
            let under = div().absolute().top(px(below)).left_0().right_0().h(px(hung[i].tall)).opacity(here);
            all.push(if rows[i].what == What::Web {
                under.child(div().absolute().left(px(16.0)).top(px(-1.0)).w(px(9.0)).h(px(14.0)).border_l_1().border_b_1().rounded_bl(px(6.0)).border_color(l.ink.opacity(0.2)))
                    .child(div().absolute().left(px(FROM)).top(px(3.0)).text_size(px(12.0)).line_height(px(18.0)).text_color(meta_tone).child(t!("Webs")))
            } else {
                under.children(hung[i].pages.iter().map(|(x, y, w, name)| div().absolute().left(px(*x)).top(px(*y)).w(px(*w)).h(px(24.0)).pl(px(27.0)).rounded(crate::look::corner::BUTTON).bg(l.ink.opacity(0.05)).flex().items_center().text_size(px(11.5)).line_height(px(15.0)).text_color(name_tone).child(name.clone())))
            }.into_any_element());
        }
        self.sites_drawn(belt, rows, items, &listed, below, now, &mut all);
        let (code, strips) = self.code_drawn(belt, now, window, cx);
        all.extend(code);
        all.extend(strips);
        // The pictures: the one that is seen large, and the ones in their rows over it.
        let mut over: Vec<AnyElement> = vec![];
        let mut large: Vec<AnyElement> = vec![];
        for &i in &listed { for ((picture, size, _), path) in items[i].pictures.iter().zip(rows[i].steps.iter().flat_map(|s| &s.pictures)) {
            let Some(p) = belt.prints.get(picture) else { continue };
            // In the list it is in its row again.
            if p.gone.is_some() && mode != Mode::Open { continue; }
            let ((x, y, w, h), round, left) = belt.picture(p, belt.lines.get(&items[i].id), Some(*size), now);
            let light = p.light.value() * ease_out(((1.0 - left) * 0.52 / 0.32).min(1.0));
            let (still, front) = (!p.small.moving() && belt.lines.get(&items[i].id).is_none_or(|l| l.inside.goal() == 0.0), p.small.goal() < 0.5);
            let face = Face { round, turned: 0.0, rim: 0.0, lift: 0.5, at: if still && !front { THUMB } else { *size } };
            let soft = 12.0 * (1.0 - ease_out(1.0 - left));
            let print = (light > 0.01).then(|| sights::pressed(picture, round, slides, sights::print(&path.path, face, cx), cx).left(px(x)).top(px(y)).w(px(w)).h(px(h)).opacity(light)
                .when(soft > 0.3, |d| d.child(frost::veil(soft, transparent_black(), round))).into_any_element());
            if let Some(p) = belt.prints.get_mut(picture) { p.last = (x, y, w, h); }
            if front { large.extend(print) } else { over.extend(print) }
        } }
        all.append(&mut large);
        all.append(&mut over);
        for (picture, path) in rows.iter().flat_map(|r| r.steps.iter().flat_map(|s| sights::of(std::slice::from_ref(*s)))) { over.extend(self.flight_drawn(belt, picture, &path.path, items, slides, now, cx)); }

        let layer = div().absolute().inset_0().children(all);
        let layer = if leaves { frost::fade_edges(layer, |_| (px(9.0), px(0.0))).absolute().top_0().bottom_0().left(px(8.0)).right(px(8.0)).into_any_element() } else { div().absolute().top_0().bottom_0().left(px(8.0)).right(px(8.0)).child(layer).into_any_element() };
        let wide = belt.wide.clone();
        let stack = div().relative().w_full().h(px(belt.high.value().max(0.0)))
            .child(canvas(move |b, window, _| { let w = f32::from(b.size.width); if (wide.get() - w).abs() > 0.5 { wide.set(w); window.on_next_frame(|window, _| window.refresh()); } }, |_, _, _, _| {}).absolute().inset_0())
            // A new row comes from under it, and what is out of focus or has a shadow needs some air.
            .child(div().absolute().top_0().left(px(-8.0)).right(px(-8.0)).bottom(px(if mode == Mode::Live { -26.0 } else { 0.0 })).overflow_hidden().child(layer))
            .into_any_element();
        Drawn { stack, over }
    }

    #[allow(clippy::too_many_arguments)]
    fn sites_drawn(&self, belt: &mut Belt, rows: &[Row], items: &[Item], listed: &[usize], below: f32, now: Instant, all: &mut Vec<AnyElement>) {
        for &i in listed {
            let (row, item) = (&rows[i], &items[i]);
            let Some(line) = belt.lines.get(&item.id) else { continue };
            let light = (line.light.value() + 0.2 * line.up.value() * (line.light.value() * 5.0).min(1.0)).min(1.0);
            // Where its place in the row is comes after it was drawn once.
            if line.tiles.is_empty() || light <= 0.01 || line.gap.get() < 0.0 && line.up.goal() > 0.0 { continue; }
            let up = line.up.value();
            let spots: Vec<(f32, f32, f32)> = (0..line.tiles.len()).map(|n| belt.site(item, line, n, below, now)).collect();
            let shown: Vec<f32> = line.tiles.iter().map(|t| if t.from.is_some() { 1.0 } else { now.saturating_duration_since(t.born).as_secs_f32() / 0.38 * (t.born <= now) as u8 as f32 }).collect();
            let tiles: Vec<AnyElement> = line.tiles.iter().enumerate().filter(|(n, _)| shown[*n] > 0.0).map(|(n, tile)| {
                let ((x, y, side), t) = (spots[n], shown[n]);
                let grown = pop(t);
                // Each one is cut where the next one begins: seen through, they would be one over the other.
                let cut = spots.get(n + 1).filter(|next| shown[n + 1] > 0.0 && (next.1 - y).abs() < side && next.0 > x).map_or(side, |next| mix(side, (next.0 - x - 1.5).clamp(0.0, side), shown[n + 1].min(1.0)));
                let busy = item.pages && row.reads(&tile.site);
                let extra = if n >= FIT { 1.0 - up } else { 1.0 };
                let face = seen::tile(&tile.site, side).scaled(mix(0.4, 1.0, grown));
                let face = if item.pages { face.reading(busy).into_any_element() } else { face.into_any_element() };
                div().id(SharedString::from(format!("site {} {}", item.id, tile.site))).absolute().left(px(x - 8.0 * (1.0 - grown))).top(px(y)).h(px(side)).w(px(cut)).when(cut < side - 0.1, |d| d.overflow_hidden()).opacity((t * 1.8).clamp(0.0, 1.0) * extra).child(face).into_any_element()
            }).collect();
            all.push(div().absolute().inset_0().opacity(light).children(tiles).into_any_element());
            if let Some(line) = belt.lines.get_mut(&item.id) { for (tile, at) in line.tiles.iter_mut().zip(spots) { tile.last = at; } }
        }
    }

    /// One on its way to the pile, over everything of its work.
    #[allow(clippy::too_many_arguments)]
    fn flight_drawn(&self, belt: &Belt, picture: String, path: &str, items: &[Item], slides: &Rc<Vec<Slide>>, now: Instant, cx: &App) -> Option<AnyElement> {
        if belt.mode == Mode::Open || !belt.flies(&picture, now) { return None; }
        let (at, from) = belt.prints.get(&picture)?.gone?;
        let piled: Vec<&String> = items.iter().flat_map(|i| i.pictures.iter().map(|p| &p.0)).filter(|k| belt.piled(k)).collect();
        let place = piled.iter().position(|k| **k == picture)?;
        let t = (now.saturating_duration_since(at).as_secs_f32() / FLIGHT).min(1.0) * (now >= at) as u8 as f32;
        let heap = belt.heap.get() - belt.base.get();
        let (x, y, w, h) = sights::flight(t, (from.0, from.1 + HEAD, from.2, from.3), (f32::from(heap.x) + sights::landing(place, piled.len()), f32::from(heap.y) + 4.0));
        let grown = ((w - CARD.0) / (300.0 - CARD.0)).clamp(0.0, 1.0);
        // It comes straight, and takes its turn as it lands.
        let turned = if w < CARD.0 * 2.0 { sights::turned(place, piled.len()) * t } else { 0.0 };
        let face = Face { round: 5.0 + 7.0 * grown, turned, rim: 1.5, lift: 1.0, at: if t < 0.5 { (from.2, from.3) } else { CARD } };
        Some(sights::pressed(&picture, 5.0 + 7.0 * grown, slides, sights::print(path, face, cx), cx).left(px(x)).top(px(y)).w(px(w)).h(px(h)).into_any_element())
    }
}
/// Whether there is something to see under it in the list.
pub(in crate::speech) fn opens(row: &Row) -> bool {
    match row.what { What::Look => row.steps.iter().any(|s| !s.pictures.is_empty()), What::Web => !row.steps[0].webs.is_empty(), What::Pages => true, _ => row.steps.iter().any(|s| !s.detail.trim().is_empty() || !s.output.trim().is_empty()) }
}
/// How tall is what is open under a row, as last drawn. A picture has its own size.
pub(in crate::speech) fn inside(belt: Option<&Belt>, item: &Item, row: &Row) -> f32 {
    if row.what == What::Look { return item.pictures.last().map_or(0.0, |p| p.1.1); }
    belt.and_then(|b| b.lines.get(&item.id)).map_or(0.0, |l: &Line| l.tall.get())
}

#[cfg(test)]
mod tests {
    use super::{FROM, wrapped};
    #[test]
    fn pages_go_on_in_another_line_when_they_do_not_fit() {
        assert_eq!(wrapped(&[90.0, 90.0, 120.0], 600.0), (vec![(FROM, 3.0), (FROM + 95.0, 3.0), (FROM + 190.0, 3.0)], 30.0));
        assert_eq!(wrapped(&[90.0, 90.0, 120.0], 280.0), (vec![(FROM, 3.0), (FROM + 95.0, 3.0), (FROM, 32.0)], 59.0));
        // One wider than all of it is alone in its line.
        assert_eq!(wrapped(&[900.0, 90.0], 280.0).0, [(FROM, 3.0), (FROM, 32.0)]);
    }
}
