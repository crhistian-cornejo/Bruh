//! The live dictation. Plain words and tappable names share one clock and one character offset.
use super::{chips, controls, stream::StreamWords, Review};
use crate::{look::Look, room::Room, typing::menu::{self, Entry}};
use bruh_voice::technical::Term;
use gpui::{prelude::*, *};
use std::time::Instant;

pub(super) fn heading(room: &Room, l: &Look, cx: &mut Context<Room>) -> Div {
    let state = &room.parts.typing;
    let review = &state.review;
    let secs = state.born.elapsed().as_secs();
    let changed = review.terms.iter().any(|t| t.text != review.raw[t.range.clone()]);
    let label = if review.original { t!("Ver sugerencias") } else { t!("Ver original") };
    div().flex().items_center().h(px(22.0)).px(px(4.0)).gap(px(6.0)).text_size(px(11.5)).text_color(l.soft)
        .child(controls::sym("mic", 14.0, l.ink))
        .child(div().font_weight(FontWeight::MEDIUM).text_color(l.ink).child(t!("Dictando")))
        .child(format!("{}:{:02}", secs / 60, secs % 60))
        .child(div().flex_1())
        .when(changed, |d| d.child(div().id("voice-original").cursor_pointer().rounded(px(6.0)).px(px(6.0)).py(px(3.0))
            .hover(|d| d.bg(l.ink.opacity(0.06)).text_color(l.ink))
            .child(label).on_click(cx.listener(|room, _, _, cx| {
                let review = &mut room.parts.typing.review;
                review.original = !review.original;
                cx.stop_propagation();
                cx.notify();
            }))))
}

fn choices(review: &Review, term: &Term, me: WeakEntity<Room>) -> Vec<Entry> {
    let mut entries = Vec::new();
    let name = term.text.split_once(" = ").map_or(term.text.as_str(), |(name, _)| name);
    if let Some(source) = review.vocabulary.sources.get(name) {
        entries.push(Entry::header(source.clone()));
    }
    let original = &review.raw[term.range.clone()];
    let same = term.text == original;
    for keep in [true, false] {
        if !keep && same { break; }
        let on = keep == review.suggested(term);
        let title = if keep { term.text.clone() } else { original.to_owned() };
        let (me, term) = (me.clone(), term.clone());
        let row = Entry::row(title, move |_, cx| {
            let _ = me.update(cx, |room, cx| {
                room.parts.typing.review.choose(&term, keep);
                cx.notify();
            });
        }).on(on);
        entries.push(if same { row } else { row.note(if keep { t!("Usar sugerencia") } else { t!("Tal como lo oí") }) });
    }
    entries
}

fn chip(review: &Review, term: &Term, label: StreamWords, progress: f32, l: &Look, cx: &mut Context<Room>) -> AnyElement {
    let selected = review.suggested(term);
    let face = if selected {
        chips::face(term.kind, &term.text, l, cx)
    } else {
        div().flex().items_center().h(px(23.0)).rounded(px(6.0)).text_color(l.soft).border_b_1().border_color(l.soft.opacity(0.5))
    };
    let face = face.cursor_pointer().opacity(1.0 - (1.0 - progress).powi(3)).hover(|d| d.bg(l.ink.opacity(0.13)));
    let (me, term) = (cx.entity().downgrade(), term.clone());
    menu::trigger(("dictated-term", term.range.start), false, move |_, cx| {
        me.read_with(cx, |room, _| {
            let current = &room.parts.typing.review;
            if !current.terms.contains(&term) { return vec![]; }
            choices(current, &term, me.clone())
        }).unwrap_or_default()
    }, face.child(label)).into_any_element()
}

pub(super) fn words(room: &mut Room, l: &Look, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let state = &mut room.parts.typing;
    let review = &state.review;
    let (text, spans) = review.preview();
    let now = Instant::now();
    let (visible, wake) = state.voice_stream.update(&text, cx.reduce_motion(), now);
    if state.voice_stream.busy(now) { window.request_animation_frame(); }
    let mut line = div().w_full().flex().flex_none().flex_wrap().items_center().gap_y(px(3.0)).text_color(l.ink)
        .text_size(px(15.0)).line_height(px(22.0));
    // Lay out only the tail. The complete, untruncated transcript is always used for writing.
    let mut start = visible.char_indices().rev().filter(|(_, c)| c.is_whitespace()).nth(65).map_or(0, |(i, c)| i + c.len_utf8());
    let mut index = spans.partition_point(|r| r.end <= start);
    if let Some(span) = spans.get(index) { start = start.min(span.start); }
    let mut offset = visible[..start].chars().count();
    while start < visible.len() {
        let next = visible[start..].chars().next().unwrap();
        if next.is_whitespace() {
            start += next.len_utf8();
            offset += 1;
            continue;
        }
        let span = spans.get(index);
        let term = span.filter(|s| s.start == start);
        let end = if let Some(range) = term {
            range.end.min(visible.len())
        } else {
            let last = span.map_or(visible.len(), |s| s.start.min(visible.len()));
            start + visible[start..last].find(char::is_whitespace).unwrap_or(last - start)
        };
        let word = &visible[start..end];
        let label = StreamWords::new(word.to_owned(), wake.clone(), 1).at(offset);
        // The space goes after a word, so a wrapped line starts flush.
        let spaced = visible[end..].starts_with(char::is_whitespace);
        let holder = div().flex_none().max_w_full().overflow_hidden().when(spaced, |d| d.mr(px(4.0)));
        if term.is_some() {
            let light = wake.as_ref().map_or(1.0, |w| w.light(offset));
            line = line.child(holder.child(chip(review, &review.terms[index], label, light, l, cx)));
            index += 1;
        } else {
            line = line.child(holder.child(label));
        }
        offset += word.chars().count();
        start = end;
    }
    div().w_full().min_h(px(32.0)).max_h(px(103.0)).px(px(5.0)).overflow_hidden().flex().flex_col().justify_end().child(line)
}
