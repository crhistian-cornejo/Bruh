//! A group in the environment: each of its agents with what it does now, the files it is changing and the subagents it launched. The
//! conversation has one voice, so this is where the work of the others is seen.
use super::{avatar, bits, face, helpers::{self, Seen}, open, team};
use crate::{feel::{RowLight, row}, look::*, room::Room, speech::{shimmer, swap::swap, tip::{Edge, Named as _, tip}}};
use bruh_core::crew::{ASKS, bands::Work};
use bruh_figure::Mood;
use gpui::{prelude::*, *};

/// How many files of each one are seen; the rest are a number.
const FEW: usize = 4;

/// The subagents of a place: the ones at work, or the ones of its last answer.
fn launched(room: &Room, place: &str) -> Vec<Seen> {
    let live = helpers::of(room, &format!("{ASKS}{place}"));
    if !live.is_empty() { return live; }
    room.desk.read(|s| s.crew.items(place).and_then(|all| all.iter().rev().find(|i| !i.mine)).map(|i| i.helpers.iter().map(helpers::past).collect())).unwrap_or_default()
}
/// The end of a list of files, where the last one touched is, and how many are before it.
fn seen(files: &[(String, u64, u64)]) -> (&[(String, u64, u64)], usize) { let hidden = files.len().saturating_sub(FEW); (&files[hidden..], hidden) }

pub fn place(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let chat = room.chat.clone()?;
    let (all, lead) = room.desk.read(|s| (s.band_work(&chat), s.band_lead(&chat).map(|m| m.profile.id.clone())));
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let busy = all.iter().filter(|w| w.doing.is_some()).count();
    let count = if busy == 0 { String::new() } else if busy == 1 { t!("1 trabajando").into() } else { tf!("{n} trabajando", n = busy) };
    let head = div().flex().items_center().pt(px(6.0)).px(px(8.0)).pb(px(6.0)).text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::SEMIBOLD).child(t!("Equipo")).child(div().flex_1())
        .child(swap("squad-count", if busy == 0 { "" } else { "some" }, vec![(count, Some(l.soft))]).sized(12.0, FontWeight::MEDIUM));
    let light = room.parts.crew.squad.get_or_insert_with(|| cx.new(|_| RowLight::new(f32::from(crate::look::corner::ROW)))).clone();
    let mut rows = vec![];
    // Who answers for the group goes first, and the rest stay where they are whatever they do.
    let mut all = all;
    all.sort_by_key(|w| lead.as_ref() != Some(&w.id));
    for w in &all { rows.push(one(room, w, lead.as_ref() == Some(&w.id), &light, window, cx)); }
    let kept = room.desk.read(|s| s.chat(&chat).and_then(|c| c.band.as_ref()).map(|b| b.memory.clone())).unwrap_or_default();
    let count = kept.lines().filter(|l| !l.trim().is_empty()).count();
    let cloud = computer(room, &chat, cx);
    let memory = (count > 0).then(|| {
        let first = kept.lines().map(|l| l.trim().trim_start_matches(['-', '*', '•']).trim()).find(|l| !l.is_empty()).unwrap_or_default().to_owned();
        row(&light, "squad-memory").w_full().flex_none().h(px(46.0)).px(px(8.0)).flex().items_center().gap(px(10.0)).rounded(crate::look::corner::ROW).cursor_pointer().active(move |s| s.bg(l.ink.opacity(0.1)))
            .child(div().size(px(28.0)).flex_none().flex().items_center().justify_center().child(glyph("brain", 17.0, l.soft)))
            .child(div().flex_1().min_w_0().flex().flex_col()
                .child(div().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(t!("Memoria del grupo")))
                .child(div().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(first)))
            .when(count > 1, |d| d.child(div().flex_none().text_size(px(11.0)).text_color(l.faint).child(count.to_string())))
            .on_click(cx.listener(move |room, _, window, cx| super::bands::edit(room, &chat, window, cx)))
    });
    Some(div().w_full().flex_none().flex().flex_col().child(head).child(crate::feel::rows(&light, l.ink.opacity(0.06)).w_full().flex().flex_col().children(rows).children(cloud).children(memory)).into_any_element())
}

/// The one computer of the cloud, as it is for this group: who has it, or for whom everybody stands still. With nobody in it, or with a
/// plan that is not shared, there is nothing to say.
fn computer(room: &Room, chat: &str, cx: &mut Context<Room>) -> Option<AnyElement> {
    let l = Look::of(cx);
    let (words, first) = room.desk.read(|s| {
        let t = &s.instabox;
        if !t.on { return None; }
        if let Some(f) = t.first.as_ref().filter(|f| f.until > bruh_core::model::now()) { return Some((tf!("Solo @{name} hasta las {hour}", name = f.name, hour = bruh_core::routine::at_hour(f.until)), Some(f.why.clone()))); }
        let waits = t.waiting.iter().any(|w| w.band == chat);
        let h = t.holder.as_ref()?;
        if h.band == chat { return Some((match t.line() { 0 => t!("La usa este grupo").into(), 1 => t!("La usa este grupo · 1 grupo espera").into(), n => tf!("La usa este grupo · {n} grupos esperan", n = n) }, None)); }
        let name = s.chat(&h.band).map(|c| c.title.clone()).unwrap_or_default();
        Some((if waits { tf!("En espera · la usa «{name}»", name = name) } else { tf!("La usa «{name}»", name = name) }, None))
    })?;
    let paused = first.is_some();
    let body = div().id("squad-cloud").w_full().flex_none().h(px(46.0)).px(px(8.0)).flex().items_center().gap(px(10.0))
        .child(div().size(px(28.0)).flex_none().flex().items_center().justify_center().child(glyph(if paused { "pause" } else { "cloud" }, 17.0, l.soft)))
        .child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().min_w_0().truncate().text_size(px(13.0)).line_height(px(17.0)).font_weight(FontWeight::MEDIUM).child(t!("Computadora en la nube")))
            .child(div().min_w_0().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(words)))
        .when(paused, |d| d.child(tip("tip squad-resume", t!("Reanudar")).edge(Edge::Trailing).child(crate::sides::action("squad-resume", "play", t!("Reanudar"), false, cx).on_click(cx.listener(|room, _, _, cx| { room.desk.resume_instabox(); cx.notify(); })))));
    Some(match first { Some(why) => tip("tip squad-cloud", why).child(body).into_any_element(), None => body.into_any_element() })
}

fn one(room: &mut Room, w: &Work, lead: bool, light: &Entity<RowLight>, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let id = SharedString::from(format!("squad-{}", w.id));
    let tone = room.desk.read(|s| s.crew.member(&w.id).map(|m| avatar::guise(&m.profile))).unwrap_or_default();
    let picture = face(room, tone, if w.doing.is_some() { Mood::Thinking } else { Mood::Calm }, 28.0, None, window, cx);
    let plain = |words: String| div().min_w_0().truncate().child(words).into_any_element();
    let under = match (&w.doing, &w.ended) {
        _ if w.asks => div().text_color(l.ink).child(t!("Te necesita")).into_any_element(),
        (Some(_), _) if !w.waits.is_empty() => shimmer(tf!("Espera a {names}", names = super::bands::listed(&w.waits))).into_any_element(),
        (Some(_), _) if w.quiet.is_some() => plain(tf!("Sin señales desde hace {time}", time = bruh_core::crew::helpers::length((w.quiet.unwrap_or_default() / 60.0).floor() * 60.0))),
        (Some((doing, _)), _) => shimmer(bruh_lang::tr(super::doing_word(doing)).to_owned()).into_any_element(),
        (None, Some((true, _, why))) => div().min_w_0().truncate().text_color(l.bad).child(if why.is_empty() { t!("No pudo terminar").to_owned() } else { why.clone() }).into_any_element(),
        // What it said last tells more than what it was asked, that is in its tip.
        (None, Some((_, _, said))) if !said.is_empty() => plain(super::rail::first_line(said)),
        (None, _) => plain(t!("Libre").into()),
    };
    let end = match (&w.doing, &w.ended) { (Some((_, since)), _) => Some(bits::elapsed(*since).into_any_element()), (None, Some((_, took, _))) if *took >= 1.0 => Some(div().child(bruh_core::crew::helpers::length(*took)).into_any_element()), _ => None };
    let behind = if w.queued > 0 { Some(if w.queued == 1 { t!("1 en espera").to_owned() } else { tf!("{n} en espera", n = w.queued) }) } else { None };
    let to = w.place.clone();
    let body = row(light, id.clone()).w_full().flex_none().h(px(46.0)).px(px(8.0)).flex().items_center().gap(px(10.0)).rounded(crate::look::corner::ROW).cursor_pointer().active(move |s| s.bg(l.ink.opacity(0.1)))
        .child(picture)
        .child(div().flex_1().min_w_0().flex().flex_col()
            .child(div().flex().items_center().gap(px(6.0)).text_size(px(13.0)).line_height(px(17.0)).child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).child(w.name.clone()))
                .when(lead, |d| d.child(div().flex_none().text_size(px(11.0)).text_color(l.faint).child(t!("Líder")))))
            .child(div().min_w_0().flex().overflow_hidden().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(under)))
        .child(div().flex_none().flex().flex_col().items_end().text_size(px(11.0)).line_height(px(16.0)).text_color(l.faint).font_features(crate::cards::tabular()).when(w.asks, |d| d.child(glyph("hand", 14.0, l.ink))).children(end.filter(|_| !w.asks)).children(behind))
        .on_click(cx.listener(move |room, _, window, cx| open(room, to.clone(), window, cx)));
    let body: AnyElement = if w.task.is_empty() { body.into_any_element() } else { tip(SharedString::from(format!("tip {id}")), w.task.chars().take(180).collect::<String>()).child(body).into_any_element() };
    let (files, hidden) = seen(&w.files);
    let last = files.len();
    let figures = FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]));
    let lines = files.iter().enumerate().map(|(n, (path, added, removed))| {
        // The one in its hands says so with its ink.
        let now = w.doing.is_some() && n + 1 == last;
        let key = SharedString::from(format!("{id} {path}"));
        let name = path.rsplit(['/', '\\']).next().unwrap_or(path).to_owned();
        div().id(key).h(px(24.0)).pl(px(46.0)).pr(px(8.0)).flex().items_center().gap(px(6.0)).rounded(crate::look::corner::ROW).cursor_pointer().hover(move |s| s.bg(l.ink.opacity(0.05))).text_size(px(12.0)).line_height(px(16.0))
            .child(glyph(if now { "pencil" } else { "file" }, 12.0, if now { l.ink } else { l.faint })).child(div().flex_1().min_w_0().truncate().text_color(if now { l.ink } else { l.soft }).child(name))
            .child(div().flex_none().flex().gap(px(5.0)).text_size(px(11.0)).font_features(figures.clone())
                .when(*added > 0, |d| d.child(div().text_color(l.good).child(format!("+{added}")))).when(*removed > 0, |d| d.child(div().text_color(l.bad).child(format!("−{removed}")))))
            .says(path.clone(), "")
            .on_click(cx.listener(|room, _, _, cx| crate::review::open_project(room, cx))).into_any_element()
    }).collect::<Vec<_>>();
    let more = (hidden > 0).then(|| div().h(px(20.0)).pl(px(64.0)).text_size(px(11.0)).line_height(px(16.0)).text_color(l.faint).child(if hidden == 1 { t!("y 1 archivo más").to_owned() } else { tf!("y {n} archivos más", n = hidden) }));
    let helpers = launched(room, &w.place);
    let helpers = (!helpers.is_empty()).then(|| div().w_full().pl(px(38.0)).pb(px(2.0)).flex().flex_col().children(team::under_agent(room, &w.id, &helpers, window, cx)));
    div().w_full().flex_none().flex().flex_col().child(body).children(more).children(lines).children(helpers).into_any_element()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_last_files_touched_are_the_ones_seen() {
        let files: Vec<(String, u64, u64)> = (0..6).map(|n| (n.to_string(), 0, 0)).collect();
        let (some, hidden) = super::seen(&files);
        assert_eq!((some[0].0.as_str(), some.len(), hidden), ("2", 4, 2));
        assert_eq!(super::seen(&files[..1]).1, 0);
    }
}
