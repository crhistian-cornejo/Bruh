//! A conversation as its app shows it: theirs at the left and one's own at the right, in days and runs, with their pictures,
//! films, sound and papers inside the balloons. Only what is in sight is drawn, and what came before is read on the way up.
use super::{bubble::{self, Skin, Style, bubble, skin}, pictures::{self, Shot}, *};
use crate::{cards, speech::tip::tip};
use bruh_core::inbox::{Form, Media, Message, Reply, talk::{self, Piece}};
use chrono::{Datelike, Local, TimeZone};
use gpui::{HighlightStyle, InteractiveText, ListAlignment, ListOffset, ListScrollEvent, ListState, StyledText, UnderlineStyle, list};
use std::{path::Path, rc::Rc};

/// The widest a balloon gets, and the face beside the speakers of a group.
const BUBBLE: f32 = 440.0;
const FACE: f32 = 24.0;
/// The widest a picture or a film is drawn.
const PICTURE: f32 = 270.0;

/// What goes under the last message.
#[derive(Clone, PartialEq)]
pub enum Tail { Sent(String, bool), Status(String), Error(String) }

#[derive(Default)]
struct Shown { /** The other one, in a chat of two. */ who: String, all: Vec<Message>, pieces: Vec<Piece>, tail: Vec<Tail>, group: bool, source: Source, link: Option<String>, width: f32, direct: Option<Rc<Direct>>, room: Option<WeakEntity<Room>> }
impl Shown { fn style(&self) -> Style { Style::of(self.source) } }
/// With a line of Bruh's own to it: how a file is asked for, and what each one that is not here says.
struct Direct { room: WeakEntity<Room>, item: String, chat: String, says: HashMap<String, &'static str> }
impl Direct {
    fn of(room: &Room, item: &Item, all: &[Message], cx: &Context<Room>) -> Option<Rc<Direct>> {
        if !item.direct { return None; }
        let says = all.iter().filter(|m| m.media.as_ref().is_some_and(|m| m.path.is_empty())).map(|m| (m.id.clone(), room.parts.inbox.wa.absent(&m.id))).collect();
        Some(Rc::new(Direct { room: cx.weak_entity(), item: item.id.clone(), chat: item.thread.clone(), says }))
    }
}
/// What the drawn list was made from, to know when it changes.
#[derive(Default, PartialEq)]
struct Print { new: std::sync::Arc<Vec<Message>>, older: usize, tail: Vec<Tail>, width: u32, asked: usize }

/// The conversation that is open.
pub struct Open {
    pub id: String,
    older: Vec<Message>,
    /// There is nothing before these.
    all: bool,
    loading: bool,
    list: ListState,
    shown: Rc<Shown>,
    print: Print,
}

#[cfg(feature = "puppet")]
impl Open {
    /// Puts the item so many from the end at the top.
    pub fn up(&self, items: usize) { self.list.scroll_to(ListOffset { item_ix: self.list.item_count().saturating_sub(items), offset_in_item: px(0.0) }); }
    pub fn count(&self) -> usize { self.shown.all.len() }
}

/// Brings the drawn list up to what there is now. What was in sight stays where it is when something comes before it.
fn sync(room: &mut Room, item: &Item, tail: Vec<Tail>, width: f32, cx: &mut Context<Room>) {
    let s = &mut room.parts.inbox;
    if s.chat.as_ref().is_none_or(|c| c.id != item.id) {
        let list = ListState::new(0, ListAlignment::Bottom, px(400.0));
        let here = cx.weak_entity();
        list.set_scroll_handler(move |e: &ListScrollEvent, _, cx| if e.visible_range.start < 3 { let _ = here.update(cx, more); });
        s.chat = Some(Open { id: item.id.clone(), older: vec![], all: false, loading: false, list, shown: Rc::default(), print: Print::default() });
    }
    let link = super::link(item);
    let Some(open) = s.chat.as_ref() else { return };
    let print = Print { new: item.talk.clone(), older: open.older.len(), tail, width: width as u32, asked: s.wa.turn };
    if print == open.print && !open.shown.all.is_empty() { return; }
    let all = talk::tidy(open.older.iter().chain(item.talk.iter()).cloned().collect());
    let direct = Direct::of(room, item, &all, cx);
    let Some(open) = room.parts.inbox.chat.as_mut() else { return };
    let pieces = talk::pieces(&all);
    let (before, after) = (open.shown.pieces.len() + open.shown.tail.len(), pieces.len() + print.tail.len());
    let added_before = open.shown.all.first().and_then(|first| all.iter().position(|m| m.id == first.id)).unwrap_or(0);
    let wider = open.shown.width as u32 != print.width;
    open.shown = Rc::new(Shown { who: item.who.clone(), all, pieces, tail: print.tail.clone(), group: item.many, source: item.source, link, width, direct, room: Some(cx.weak_entity()) });
    open.print = print;
    let top = open.list.logical_scroll_top();
    open.list.splice(0..before, after);
    // At the end it follows the end; further up it keeps what was being read.
    if before > 0 && top.item_ix < before && !wider {
        let shift = if added_before > 0 { after.saturating_sub(before) } else { 0 };
        open.list.scroll_to(ListOffset { item_ix: (top.item_ix + shift).min(after.saturating_sub(1)), offset_in_item: top.offset_in_item });
    }
}

/// A page of what came before, read when the top comes near.
pub fn more(room: &mut Room, cx: &mut Context<Room>) {
    let item = room.parts.inbox.chat.as_ref().and_then(|c| super::all(room).into_iter().find(|i| i.id == c.id));
    let s = &mut room.parts.inbox;
    let (Some(item), Some(open)) = (item, s.chat.as_mut()) else { return };
    if open.all || open.loading || item.chats.is_empty() { return; }
    // Made up conversations never lead to the real databases.
    let Some(path) = s.dbs.get(&item.source).cloned().or_else(|| super::database(item.source).filter(|_| !s.fake)) else { return };
    let Some(before) = open.shown.all.first().map(|m| m.date) else { return };
    open.loading = true;
    let id = item.id.clone();
    cx.spawn(async move |this, cx| {
        let found = cx.background_executor().spawn(async move { bruh_core::inbox::local::older(item.source, &path, &item.chats, before) }).await;
        let _ = this.update(cx, |room, cx| {
            let Some(open) = room.parts.inbox.chat.as_mut().filter(|c| c.id == id) else { return };
            open.loading = false;
            match found {
                Ok(mut found) if !found.is_empty() => { found.append(&mut open.older); open.older = found; cx.notify(); }
                // Nothing before, or it cannot be read: it is not asked again while this stays open.
                _ => open.all = true,
            }
        });
    }).detach();
}

/// The one conversation read alone: as tall as there is, the newest at the foot.
pub fn whole(room: &mut Room, item: &Item, tail: Vec<Tail>, width: f32, cx: &mut Context<Room>) -> AnyElement {
    sync(room, item, tail, width, cx);
    let Some(open) = room.parts.inbox.chat.as_ref() else { return div().into_any_element() };
    let (shown, state) = (open.shown.clone(), open.list.clone());
    let key: Rc<str> = item.id.as_str().into();
    let body = list(state.clone(), move |at, _, cx| {
        let l = Look::of(cx);
        let inside = if let Some(piece) = shown.pieces.get(at) { drawn(&shown, *piece, &key, &l, cx) }
            else { shown.tail.get(at - shown.pieces.len()).map_or_else(|| div().into_any_element(), |t| under(shown.source, t, &l, cx)) };
        div().w_full().flex().justify_center().when(at == 0, |d| d.pt(px(6.0))).when(at + 1 == shown.pieces.len() + shown.tail.len(), |d| d.pb(px(10.0)))
            .child(div().w_full().max_w(px(shown.width + 28.0)).px(px(14.0)).child(inside)).into_any_element()
    }).size_full();
    let faded = state.clone();
    div().flex_1().min_h_0().w_full().flex().flex_col().child(
        crate::frost::fade_edges(div().flex_1().min_h_0().w_full().child(body), move |_| {
            (px(if faded.logical_scroll_top().item_ix > 0 { 16.0 } else { 0.0 }), px(if faded.is_scrolled_to_end() == Some(false) { 22.0 } else { 0.0 }))
        }).flex_1().min_h_0().flex().flex_col()).into_any_element()
}

/// The last few of one, where several are read together.
pub fn last(item: &Item, width: f32, l: &Look, cx: &mut App) -> AnyElement {
    let from = item.talk.len().saturating_sub(6);
    let shown = Shown { who: item.who.clone(), all: item.talk[from..].to_vec(), pieces: talk::pieces(&item.talk[from..]), group: item.many, source: item.source, link: super::link(item), width, tail: vec![], direct: None, room: None };
    let drawn: Vec<AnyElement> = shown.pieces.iter().map(|p| drawn(&shown, *p, &item.id, l, cx)).collect();
    div().w_full().flex().flex_col().children(drawn).into_any_element()
}

fn under(source: Source, tail: &Tail, l: &Look, cx: &mut App) -> AnyElement {
    match tail {
        Tail::Sent(words, sure) => div().w_full().pt(px(10.0)).flex().flex_col().items_end()
            .when(!words.is_empty(), |d| d.child(super::compose::said(source, true, div().child(words.clone()), l, cx)))
            .child(div().flex().items_center().gap(px(5.0)).text_size(text::SMALL).text_color(l.soft).children(sure.then(|| glyph("check", 12.0, l.soft))).child(if *sure { t!("Enviado") } else { t!("Sin confirmar") })).into_any_element(),
        Tail::Status(words) => div().w_full().pt(px(8.0)).flex().justify_center().text_size(text::SMALL).line_height(px(14.0)).text_color(l.faint).child(words.clone()).into_any_element(),
        Tail::Error(why) => div().w_full().pt(px(8.0)).text_size(text::NOTE).line_height(px(17.0)).text_color(l.bad).child(why.clone()).into_any_element(),
    }
}

fn day_words(date: f64) -> String {
    let (day, today) = (talk::day(date), talk::day(bruh_core::model::now()));
    match (today - day).num_days() {
        0 => t!("Hoy").into(),
        1 => t!("Ayer").into(),
        2..=6 => { let name = bruh_lang::weekday(day.weekday().num_days_from_monday() as usize); let mut c = name.chars(); c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default() }
        _ if day.year() == today.year() => bruh_lang::day_month_long(day.day(), day.month()),
        _ => format!("{} {}", bruh_lang::day_month_long(day.day(), day.month()), day.year()),
    }
}
fn clock(date: f64) -> String { Local.timestamp_opt(date as i64, 0).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default() }

/// A pause this long says its hour over what comes after it, as Messages does.
const PAUSE: f64 = 3600.0;
/// A thin line at each side of what says the day: where one ends is seen without reading.
fn between(inside: Div, l: &Look) -> Div {
    let line = || div().flex_1().h(px(1.0)).bg(l.ink.opacity(0.08));
    div().w_full().flex().items_center().gap(px(10.0)).child(line()).child(inside.flex_none()).child(line())
}
/// «Hoy 19:45» in the middle, with no frame.
fn stamp(date: f64, l: &Look) -> Div {
    div().w_full().pt(px(14.0)).pb(px(2.0)).flex().justify_center().gap(px(4.0)).text_size(text::SMALL).line_height(px(14.0)).text_color(l.soft)
        .child(div().font_weight(FontWeight::SEMIBOLD).child(day_words(date))).child(clock(date))
}

fn drawn(shown: &Shown, piece: Piece, key: &str, l: &Look, cx: &mut App) -> AnyElement {
    let style = shown.style();
    // After a pause the same day: the day itself already brings its hour.
    let paused = |at: usize| style == Style::Messages && at > 0 && talk::day(shown.all[at - 1].date) == talk::day(shown.all[at].date) && shown.all[at].date - shown.all[at - 1].date > PAUSE;
    let (from, row) = match piece {
        Piece::Day(date) if style == Style::Messages => return div().w_full().pt(px(14.0)).pb(px(4.0)).child(between(stamp(date, l).w_auto().pt_0().pb_0(), l)).into_any_element(),
        Piece::Day(date) => {
            let pill = div().px(px(10.0)).py(px(3.0)).text_size(text::SMALL).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(l.soft).child(day_words(date));
            let skin = skin(style, false, false, l, cx);
            let pill = if style == Style::WhatsApp { pill.rounded(px(style.corner())).bg(skin.fill) } else { pill.rounded_full().bg(l.ink.opacity(0.055)) };
            return div().w_full().pt(px(14.0)).pb(px(6.0)).child(between(pill, l)).into_any_element();
        }
        Piece::Said { at, first, last } => { let m = &shown.all[at]; let inside = balloon_of(shown, m, &format!("{key}-{}", m.id), first, last, l, cx); (at, row(shown, m, first, last, m.media.as_ref().is_some_and(|f| f.form == Form::Sticker && !f.path.is_empty()), inside, l, cx)) }
        Piece::Photos { from, to, first, last } => { let inside = grid(shown, &shown.all[from..to], key, first, last, l, cx); (from, row(shown, &shown.all[to - 1], first, last, true, inside, l, cx)) }
    };
    if paused(from) { div().w_full().child(stamp(shown.all[from].date, l)).child(row).into_any_element() } else { row }
}

/// A balloon in its place (`bare`: pictures with no words, which leave no room inside for a name): its side, and the name and the face of who speaks in a group. The time goes where its app has it: inside
/// in WhatsApp, under the last of a run, or in the middle and under the pointer in Messages.
#[allow(clippy::too_many_arguments)]
fn row(shown: &Shown, m: &Message, first: bool, last: bool, bare: bool, inside: AnyElement, l: &Look, cx: &mut App) -> AnyElement {
    let (mine, style) = (m.mine, shown.style());
    let high = style == Style::WhatsApp;
    let faces = shown.group && !mine;
    let indent = if faces { FACE + 8.0 } else { 0.0 };
    let name = (faces && first && (!high || bare) && !m.who.is_empty()).then(|| div().pl(px(indent + 12.0)).pb(px(2.0)).text_size(text::SMALL).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(if high { bubble::name(&m.who, l) } else { l.soft }).truncate().child(m.who.clone()));
    let face = faces.then(|| div().flex_none().w(px(FACE)).h(px(FACE)).when(if high { first } else { last }, |d| d.child(avatar(&m.who, &m.face, FACE, l, cx))));
    let times = (m.times > 1).then(|| div().flex_none().map(|d| if high { d.self_center() } else { d.pb(px(8.0)) }).text_size(text::SMALL).text_color(l.soft).child(format!("×{}", m.times)));
    let (left, right) = if mine { (times, None) } else { (None, times) };
    let acts = acts(shown, m, l);
    let (before, after) = if mine { (acts, None) } else { (None, acts) };
    // What became of the last of one's own, as Messages knows it.
    let fate = (style == Style::Messages && mine && shown.all.iter().rfind(|o| o.mine).is_some_and(|o| o.id == m.id)).then(|| {
        if m.read > 0.0 { Some(tf!("Leído {time}", time = clock(m.read))) } else if m.arrived && !m.sms { Some(t!("Entregado").to_owned()) } else { None }
    }).flatten();
    let below = match style { Style::Plain => last.then(|| clock(m.date)), Style::Messages => fate, Style::WhatsApp => None };
    let held = div().id(SharedString::from(format!("bandeja-globo-{}", m.id))).min_w_0().max_w(px(most(shown))).child(inside);
    let held = if style == Style::Messages { tip(SharedString::from(format!("tip globo-{}", m.id)), clock(m.date)).child(held).into_any_element() } else { held.into_any_element() };
    div().w_full().flex().flex_col().pt(px(if first { 8.0 } else { 2.0 })).when(mine, |d| d.items_end())
        .children(name)
        .child(div().group("globo").w_full().flex().map(|d| if high { d.items_start() } else { d.items_end() }).gap(px(8.0)).when(mine, |d| d.justify_end())
            .children(face).children(before).children(left).child(held).children(right).children(after))
        .children(below.map(|words| div().pt(px(4.0)).px(px(if style == Style::Messages { 4.0 } else { 12.0 })).when(!mine, |d| d.pl(px(indent + 12.0))).text_size(text::TINY).line_height(px(12.0)).text_color(l.soft).child(words)))
        .into_any_element()
}
/// What can be done with one, beside its balloon while the pointer is on its line. As many as fit in the air there is left.
fn acts(shown: &Shown, m: &Message, l: &Look) -> Option<Div> {
    let room = shown.room.clone()?;
    if m.note || m.id.starts_with("yendo") { return None; }
    let act = |what: &str, icon: &str, words: &'static str, run: Rc<dyn Fn(&mut Room, &mut Window, &mut Context<Room>)>| {
        let (id, room) = (SharedString::from(format!("globo-{what}-{}", m.id)), room.clone());
        super::compose::act(id, icon, words, l, move |_, window, cx| { let _ = room.update(cx, |room, cx| run(room, window, cx)); })
    };
    let mut all = vec![];
    if let Some(direct) = &shown.direct {
        let (item, said) = (direct.item.clone(), Reply { id: m.id.clone(), mine: m.mine, who: m.who.clone(), text: m.words() });
        all.push(act("responder", "reply", t!("Responder"), Rc::new(move |room, window, cx| super::wa::answer(room, &item, said.clone(), window, cx))));
    }
    let photo = m.media.as_ref().filter(|f| f.form == Form::Photo && !f.path.is_empty()).map(|f| f.path.clone());
    let text = m.text.trim().to_owned();
    if !text.is_empty() || photo.is_some() { all.push(act("copiar", "copy", t!("Copiar"), Rc::new(move |room, _, cx| copy(room, &text, photo.clone(), cx)))); }
    if let Some(path) = m.media.as_ref().filter(|f| !f.path.is_empty()).map(|f| std::path::PathBuf::from(&f.path)) { all.push(act("carpeta", "folder-open", cards::files::folder_tip(), Rc::new(move |_, _, cx| cx.reveal_path(&path)))); }
    let air = shown.width - most(shown) - if shown.group { FACE + 8.0 } else { 0.0 };
    all.truncate(((air - 8.0) / 27.0).max(1.0) as usize);
    (!all.is_empty()).then(|| div().flex_none().self_center().flex().gap(px(1.0)).invisible().group_hover("globo", |s| s.visible()).children(all))
}
/// The words, or the picture itself when there are none.
fn copy(room: &mut Room, text: &str, photo: Option<String>, cx: &mut Context<Room>) {
    let Some(path) = photo.filter(|_| text.is_empty()) else { cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.to_owned())); return super::say(room, t!("Copiado").into(), None, cx) };
    cx.spawn(async move |this, cx| {
        let found = cx.background_executor().spawn(async move {
            let bytes = std::fs::read(path).ok()?;
            let format = match image::guess_format(&bytes).ok()? { image::ImageFormat::Png => gpui::ImageFormat::Png, image::ImageFormat::Jpeg => gpui::ImageFormat::Jpeg, image::ImageFormat::WebP => gpui::ImageFormat::Webp, image::ImageFormat::Gif => gpui::ImageFormat::Gif, _ => return None };
            Some(gpui::Image::from_bytes(format, bytes))
        }).await;
        let _ = this.update(cx, |room, cx| { let words = if let Some(image) = found { cx.write_to_clipboard(gpui::ClipboardItem::new_image(&image)); t!("Imagen copiada") } else { t!("No pude copiar la imagen.") }; super::say(room, words.into(), None, cx) });
    }).detach();
}
/// What became of one's own, as WhatsApp marks it: on its way, left, arrived and, in its blue, read.
pub fn fate(m: &Message, ink: Hsla) -> Option<AnyElement> {
    if !m.mine { return None; }
    let (icon, ink, says) = if m.id.starts_with("yendo") { ("clock", ink, t!("Enviando…")) } else { match m.fate { 0 => return None, 1 => ("check", ink, t!("Enviado")), 2 => ("checks", ink, t!("Entregado")), _ => ("checks", rgb(0x53bdeb).into(), t!("Leído")) } };
    Some(div().id(SharedString::from(format!("destino-{}", m.id))).flex_none().aria_label(says).child(glyph(icon, 13.0, ink)).into_any_element())
}
/// The one it answers, over its words: a press goes to it.
fn quote(shown: &Shown, r: &Reply, key: &str, skin: Skin, l: &Look) -> AnyElement {
    let who = if r.mine { t!("Tú").to_owned() } else if !r.who.is_empty() { r.who.clone() } else { shown.who.clone() };
    let tint = if shown.style() == Style::WhatsApp { if r.mine { rgb(if l.paper.l < 0.5 { 0x5fd693 } else { 0x1a8f4c }).into() } else { bubble::name(&who, l) } } else { skin.ink };
    let (room, id) = (shown.room.clone(), r.id.clone());
    div().id(SharedString::from(format!("bandeja-cita-{key}"))).w_full().min_w_0().mb(px(4.0)).flex().rounded(px(6.0)).overflow_hidden().bg(skin.ink.opacity(0.08)).cursor_pointer().hover(|d| d.bg(skin.ink.opacity(0.13)))
        .child(div().flex_none().w(px(3.0)).bg(tint))
        .child(div().min_w_0().px(px(8.0)).py(px(4.0)).flex().flex_col()
            .child(div().truncate().text_size(text::NOTE).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).text_color(tint).child(who))
            .child(div().line_clamp(2).text_size(text::NOTE).line_height(px(16.0)).text_color(skin.ink.opacity(0.72)).child(r.text.clone())))
        .on_click(move |_, _, cx| if let Some(room) = &room { let _ = room.update(cx, |room, cx| to(room, &id, cx)); })
        .into_any_element()
}
/// Brings one into sight, if it is among those read.
fn to(room: &mut Room, id: &str, cx: &mut Context<Room>) {
    let Some(open) = &room.parts.inbox.chat else { return };
    let Some(at) = open.shown.all.iter().position(|m| m.id == id) else { return super::say(room, t!("Ese mensaje es más antiguo.").into(), None, cx) };
    let piece = open.shown.pieces.iter().position(|p| match p { Piece::Said { at: here, .. } => *here == at, Piece::Photos { from, to, .. } => (*from..*to).contains(&at), Piece::Day(_) => false });
    if let Some(piece) = piece { open.list.scroll_to(ListOffset { item_ix: piece.saturating_sub(1), offset_in_item: px(0.0) }); cx.notify(); }
}
/// How wide a balloon can be here.
fn most(shown: &Shown) -> f32 { (shown.width * 0.82 - if shown.group { FACE + 8.0 } else { 0.0 }).clamp(170.0, BUBBLE) }

/// The words, their addresses underlined and opened the way every link of Bruh is.
fn words(key: String, text: &str) -> AnyElement {
    let found = talk::links(text);
    if found.is_empty() { return div().child(SharedString::from(text.to_owned())).into_any_element(); }
    let urls: Vec<String> = found.iter().map(|r| text[r.clone()].to_owned()).collect();
    let line = UnderlineStyle { thickness: px(1.0), color: None, wavy: false };
    let styled = StyledText::new(text.to_owned()).with_highlights(found.iter().map(|r| (r.clone(), HighlightStyle { underline: Some(line), ..Default::default() })));
    InteractiveText::new(SharedString::from(format!("bandeja-enlace-{key}")), styled).on_click(found, move |at, window, cx| cards::go(&urls[at], None, window, cx)).into_any_element()
}

/// One message as its balloon.
fn balloon_of(shown: &Shown, m: &Message, key: &str, first: bool, last: bool, l: &Look, cx: &mut App) -> AnyElement {
    let style = shown.style();
    let (tail, skin) = (style.tail(first, last), skin(style, m.mine, m.sms, l, cx));
    let text = m.text.trim();
    let inner = style == Style::WhatsApp;
    let hour = |ink: Hsla| div().flex_none().ml_auto().text_size(text::TINY).line_height(px(13.0)).text_color(ink).flex().items_center().gap(px(3.0)).child(clock(m.date)).children(fate(m, ink));
    let quiet = skin.ink.opacity(0.62);
    // In a group WhatsApp says who speaks inside the first of theirs, each with a colour.
    let name = (inner && shown.group && !m.mine && first && !m.who.is_empty()).then(|| div().truncate().text_size(text::NOTE).line_height(px(16.0)).font_weight(FontWeight::SEMIBOLD).text_color(bubble::name(&m.who, l)).child(m.who.clone()));
    // The hour stays on the last line when it fits: the words end in the blank it takes, which falls to a line of its own when not.
    let spaced = |text: &str| if inner { format!("{text}{}", "\u{a0}".repeat(if m.mine && (m.fate > 0 || m.id.starts_with("yendo")) { 16 } else { 11 })) } else { text.to_owned() };
    let worded = |words: AnyElement| if inner { div().relative().child(words).child(div().absolute().right_0().bottom(px(-1.0)).child(hour(quiet))).into_any_element() } else { words };
    let cited = m.reply.as_ref().map(|r| quote(shown, r, key, skin, l));
    if let Some(media) = &m.media {
        if media.form == Form::Sticker && !media.path.is_empty() {
            return div().flex().flex_col().gap(px(2.0)).child(sticker(media, l, cx)).when(inner, |d| d.child(hour(l.soft))).into_any_element();
        }
        // A paper's caption never repeats its name.
        let caption = (!text.is_empty() && !(media.form == Form::Document && text == media.name)).then(|| words(key.to_owned(), &spaced(text)));
        let (inside, seen) = carried(shown, media, key, skin, l, cx);
        // A picture of Messages has no balloon around it, and its words come in one of their own.
        if style == Style::Messages && seen {
            return div().flex().flex_col().gap(px(2.0)).map(|d| if m.mine { d.items_end() } else { d.items_start() }).child(inside)
                .children(caption.map(|words| bubble(style, skin, m.mine, tail, (13.0, 7.0), words))).text_size(text::BODY).line_height(px(19.0)).into_any_element();
        }
        let pad = if inner { 3.0 } else { 4.0 };
        // With no words under it, the hour is on the picture itself.
        let over = (inner && seen && caption.is_none()).then(|| div().absolute().right(px(6.0)).bottom(px(6.0)).child(pill(clock(m.date)).children(fate(m, white()))));
        let foot = match caption {
            Some(words) => Some(div().px(px(if inner { 6.0 } else { 9.0 })).pt(px(5.0)).pb(px(3.0)).child(worded(words))),
            None if inner && !seen => Some(div().flex().px(px(6.0)).mt(px(-7.0)).pb(px(2.0)).child(hour(quiet))),
            None => None,
        };
        let inside = div().flex().flex_col().children(name.map(|n| n.px(px(6.0)).pt(px(3.0)).pb(px(3.0)))).children(cited).child(div().relative().child(inside).children(over)).children(foot);
        return bubble(style, skin, m.mine, tail, (pad, pad), inside).text_size(text::BODY).line_height(px(19.0)).into_any_element();
    }
    let said = if m.note { div().text_color(quiet).italic().child(spaced(text)).into_any_element() } else { words(key.to_owned(), &spaced(text)) };
    let inside = div().min_w_0().flex().flex_col().children(name).children(cited).child(worded(said));
    bubble(style, skin, m.mine, tail, if inner { (9.0, 5.0) } else { (13.0, 7.0) }, inside).text_size(text::BODY).line_height(px(19.0)).into_any_element()
}

/// «0:12» over a picture or a film.
fn pill(words: String) -> Div {
    div().px(px(7.0)).py(px(2.0)).rounded_full().bg(black().opacity(0.55)).text_color(white()).text_size(text::SMALL).line_height(px(13.0)).font_weight(FontWeight::SEMIBOLD).flex().items_center().gap(px(3.0)).child(words)
}
/// Where a file is not: what to do about it.
fn absent(shown: &Shown, key: &str) -> &'static str {
    if let Some(says) = shown.direct.as_ref().and_then(|d| d.says.get(asked(d, key)?)) { return says; }
    if shown.source == Source::WhatsApp { t!("Se descarga en WhatsApp") } else { t!("No está en este Mac") }
}
/// The message of a balloon, from its key.
fn asked<'a>(direct: &Direct, key: &'a str) -> Option<&'a str> { key.strip_prefix(direct.item.as_str())?.strip_prefix('-') }
/// Brings the file of a balloon, where there is a line to ask for it.
fn bring(shown: &Shown, key: &str) -> Option<impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static> {
    let direct = shown.direct.clone()?;
    let id = asked(&direct, key)?.to_owned();
    Some(move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| { let _ = direct.room.update(cx, |room, cx| super::wa::fetch(room, &direct.chat, &id, cx)); })
}

/// The picture to show for a file: itself, or the first look the system makes of what the window cannot read.
fn still(media: &Media, cx: &mut App) -> Shot {
    let path = Path::new(&media.path);
    let ending = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let own = matches!(media.form, Form::Photo | Form::Sticker) && !matches!(ending.as_str(), "heic" | "heif");
    if !media.path.is_empty() && own { return pictures::shot(&media.path, pictures::SHOT, cx); }
    if !media.thumb.is_empty() { return pictures::shot(&media.thumb, pictures::SHOT, cx); }
    if media.path.is_empty() { return Shot::Gone; }
    match cards::look(path, cx) { Some((file, _)) => pictures::shot(&file.to_string_lossy(), pictures::SHOT, cx), None => Shot::Loading }
}

/// A picture or a film, in its own shape.
fn pictured(shown: &Shown, media: &Media, key: &str, l: &Look, cx: &mut App) -> Option<AnyElement> {
    let shot = still(media, cx);
    if matches!(shot, Shot::Gone) && media.path.is_empty() { return None; }
    let seen = match &shot { Shot::Ready(_, ratio) => Some(*ratio), _ => None };
    let ratio = if media.ratio > 0.0 { media.ratio } else { seen.unwrap_or(1.33) }.clamp(0.66, 1.9);
    let wide = PICTURE.min(most(shown) - 8.0).min(230.0 * ratio);
    let film = matches!(media.form, Form::Video | Form::Gif);
    // Where the hour of WhatsApp goes over it, how long it lasts goes at the other side.
    let (corner, across) = (shown.style().picture(), shown.style() == Style::WhatsApp);
    let spot = SharedString::from(format!("bandeja·{key}"));
    let away = cards::out(&spot, cx);
    let (path, here, source) = (media.path.clone(), spot.clone(), shown.source);
    let frame = div().id(SharedString::from(format!("bandeja-medio-{key}"))).relative().w(px(wide)).h(px(wide / ratio)).rounded(px(corner)).overflow_hidden().bg(l.ink.opacity(0.09))
        .children(match &shot { Shot::Ready(image, _) if !away => Some(img(image.clone()).absolute().inset_0().size_full().object_fit(ObjectFit::Cover).rounded(px(corner))), _ => None })
        .when(!away && film && !media.path.is_empty(), |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().child(cards::files::glass_face(42.0, 0.3).child(div().relative().left(px(1.5)).child(glyph("play", 18.0, white()))))))
        .when(!away && media.form == Form::Gif, |d| d.child(div().absolute().left(px(7.0)).bottom(px(7.0)).child(pill("GIF".into()))))
        .when(!away && media.form == Form::Video && media.seconds > 0.0, |d| d.child(div().absolute().map(|d| if across { d.left(px(7.0)) } else { d.right(px(7.0)) }).bottom(px(7.0)).child(pill(cards::files::clock(media.seconds)))))
        .when(media.path.is_empty(), |d| d.child(div().absolute().inset_0().flex().items_center().justify_center().bg(black().opacity(0.28)).child(pill(absent(shown, key).into()))))
        .when_some(if media.path.is_empty() { bring(shown, key) } else { None }, |d, bring| d.cursor_pointer().on_click(bring))
        .child(cards::placed(spot, corner))
        .when(!media.path.is_empty(), |d| d.cursor_pointer().aria_label(media.form.name()).on_click(move |_, window, cx| {
            // Pictures and films are looked at here; what is neither opens with its app.
            let seen = matches!(cards::files::kind(Path::new(&path)), cards::files::Media::Image | cards::files::Media::Video);
            if !seen { return cards::files::open(Path::new(&path), cx); }
            let slide = cards::Slide { path: path.clone().into(), ratio, spot: here.clone() };
            cards::enlarge(cards::Slides { all: vec![slide], at: 0, by: source.name().into(), follow: None }, window, cx)
        }));
    Some(frame.into_any_element())
}

/// What a balloon carries besides words, and whether it is a picture in sight.
fn carried(shown: &Shown, media: &Media, key: &str, skin: Skin, l: &Look, cx: &mut App) -> (AnyElement, bool) {
    if matches!(media.form, Form::Photo | Form::Video | Form::Gif | Form::Sticker) { if let Some(seen) = pictured(shown, media, key, l, cx) { return (seen, true); } }
    (plated(shown, media, key, skin.ink, cx), false)
}
/// What is not a picture, or is one that is not here.
fn plated(shown: &Shown, media: &Media, key: &str, ink: Hsla, cx: &mut App) -> AnyElement {
    let wide = 250.0_f32.min(most(shown) - 8.0);
    let plate = |id: &str| div().id(SharedString::from(format!("bandeja-{id}-{key}"))).w_full().min_w(px(wide)).flex().items_center().gap(px(9.0)).p(px(8.0)).rounded(px(shown.style().picture().min(13.0))).bg(ink.opacity(0.09));
    let missing = media.path.is_empty();
    let path = media.path.clone();
    let two = |first: String, second: String| div().flex_1().min_w_0().flex().flex_col()
        .child(div().truncate().text_size(text::BODY).line_height(px(16.0)).font_weight(FontWeight::MEDIUM).child(first))
        .child(div().truncate().text_size(text::SMALL).line_height(px(14.0)).text_color(ink.opacity(0.62)).child(second));
    let disc = |icon: &str| div().flex_none().size(px(30.0)).rounded_full().bg(ink.opacity(0.12)).flex().items_center().justify_center().child(glyph(icon, 14.0, ink));
    match media.form {
        Form::Photo | Form::Video | Form::Gif | Form::Sticker => {
            // A group has no address of its own: the app itself is opened.
            let link = (shown.source == Source::WhatsApp && shown.direct.is_none()).then(|| shown.link.clone().unwrap_or_else(|| "whatsapp://".into()));
            plate("falta").child(disc(if media.form == Form::Video { "film" } else { "image" })).child(two(media.form.name().into(), absent(shown, key).into()))
                .when_some(bring(shown, key), |d, bring| d.cursor_pointer().on_click(bring))
                .children(link.map(|url| div().id(SharedString::from(format!("bandeja-ir-{key}"))).flex_none().px(px(9.0)).py(px(3.0)).rounded_full().bg(ink.opacity(0.12)).text_size(text::SMALL).font_weight(FontWeight::MEDIUM).cursor_pointer()
                    .child(t!("Abrir en WhatsApp")).on_click(move |_, _, cx| cx.open_url(&url))))
                .into_any_element()
        }
        Form::Audio => {
            let heard = super::note::heard(&media.path, cx);
            let sound = crate::sound::heard(&media.path, cx);
            let length = if media.seconds > 0.0 { media.seconds } else { sound.as_ref().map_or(0.0, |s| s.length) };
            let length = if length > 0.0 { cards::files::clock(length) } else { String::new() };
            // On the colour of its app, in the ink of the balloon: what has been heard, whole, and the rest dimmer.
            let bars = div().w_full().flex().child(crate::sound::wave(sound, Some(heard.map_or(0.0, |h| h.0)), ink, 24.0));
            plate("audio").bg(ink.opacity(0.0)).py(px(3.0)).child(disc(if heard.is_some_and(|h| h.1) { "pause" } else { "play" })).child(div().flex_1().min_w_0().flex().flex_col().child(bars)
                    .when(missing, |d| d.child(div().truncate().text_size(text::SMALL).line_height(px(14.0)).text_color(ink.opacity(0.62)).child(absent(shown, key)))))
                .child(div().flex_none().text_size(text::SMALL).text_color(ink.opacity(0.62)).child(length))
                .when(!missing, |d| d.cursor_pointer().aria_label(Form::Audio.name()).on_click({ let room = shown.room.clone(); move |_, _, cx| match &room { Some(room) => super::note::toggle(&path, room.clone(), cx), None => cards::files::open(Path::new(&path), cx) } }))
                .when_some(if missing { bring(shown, key) } else { None }, |d, bring| d.cursor_pointer().on_click(bring))
                .into_any_element()
        }
        Form::Document => {
            let name = if media.name.is_empty() { Form::Document.name().to_owned() } else { media.name.clone() };
            // Its sheet by its real name; the file of its app may be named otherwise.
            let kind = Path::new(if missing { &media.name } else { &media.path }).to_path_buf();
            let weight = if media.size > 0 { cards::files::weight(media.size) } else { String::new() };
            let under = if missing { absent(shown, key).to_owned() } else { weight };
            plate("papel").child(cards::files::sheet(&kind, 32.0, cx)).child(two(cards::files::middle(&name, 30), under))
                .when(!missing, |d| d.cursor_pointer().aria_label(name.clone()).on_click(move |_, window, cx| cards::peruse(Path::new(&path).to_path_buf(), window, cx)))
                .when_some(if missing { bring(shown, key) } else { None }, |d, bring| d.cursor_pointer().on_click(bring))
                .into_any_element()
        }
    }
}

fn sticker(media: &Media, l: &Look, cx: &mut App) -> AnyElement {
    let shot = still(media, cx);
    div().size(px(112.0)).map(|d| match shot { Shot::Ready(image, _) => d.child(img(image).size_full().object_fit(ObjectFit::Contain)), _ => d.rounded(corner::PANEL).bg(l.ink.opacity(0.07)) }).into_any_element()
}

/// Several pictures in a row, as one block of squares; each opens large among the others.
fn grid(shown: &Shown, all: &[Message], key: &str, first: bool, last: bool, l: &Look, cx: &mut App) -> AnyElement {
    let style = shown.style();
    let skin = skin(style, all[0].mine, all[0].sms, l, cx);
    let corner = if style == Style::WhatsApp { style.picture() } else { 11.0 };
    let columns = if all.len() == 2 || all.len() == 4 { 2 } else { 3 };
    let wide = PICTURE.min(most(shown) - 8.0);
    let side = ((wide - 3.0 * (columns as f32 - 1.0)) / columns as f32).floor();
    let spot = |n: usize| SharedString::from(format!("bandeja·{key}·{n}"));
    let paths: Rc<Vec<cards::Slide>> = Rc::new(all.iter().enumerate().filter_map(|(n, m)| Some((n, m.media.as_ref()?))).filter(|m| !m.1.path.is_empty()).map(|(n, m)| cards::Slide { path: m.path.clone().into(), ratio: if m.ratio > 0.0 { m.ratio } else { 1.0 }, spot: spot(n) }).collect());
    let source = shown.source;
    let tiles: Vec<AnyElement> = all.iter().enumerate().filter_map(|(n, m)| {
        let media = m.media.as_ref()?;
        let shot = still(media, cx);
        let here = spot(n);
        let away = cards::out(&here, cx);
        let (paths, path) = (paths.clone(), std::path::PathBuf::from(&media.path));
        Some(div().id(SharedString::from(format!("bandeja-foto-{key}-{n}-{}", m.id))).relative().size(px(side)).rounded(px(corner)).overflow_hidden().bg(l.ink.opacity(0.09))
            .children(match shot { Shot::Ready(image, _) if !away => Some(img(image).size_full().object_fit(ObjectFit::Cover).rounded(px(corner))), _ => None })
            .child(cards::placed(here, corner))
            .when(!media.path.is_empty(), |d| d.cursor_pointer().aria_label(Form::Photo.name()).on_click(move |_, window, cx| {
                let at = paths.iter().position(|p| p.path == path).unwrap_or(0);
                cards::enlarge(cards::Slides { all: (*paths).clone(), at, by: source.name().into(), follow: None }, window, cx)
            }))
            .into_any_element())
    }).collect();
    let block = div().relative().w(px(side * columns as f32 + 3.0 * (columns as f32 - 1.0))).flex().flex_wrap().gap(px(3.0)).children(tiles);
    // Messages leaves them with nothing around.
    if style == Style::Messages { return block.into_any_element(); }
    let hour = (style == Style::WhatsApp).then(|| div().absolute().right(px(6.0)).bottom(px(6.0)).child(pill(clock(all[all.len() - 1].date)).children(fate(&all[all.len() - 1], white()))));
    let pad = if style == Style::WhatsApp { 3.0 } else { 4.0 };
    bubble(style, skin, all[0].mine, style.tail(first, last), (pad, pad), block.children(hour)).into_any_element()
}

/// Two colours for each, crossed in dots: who has no picture is told apart by more than two letters.
const TONES: [[u32; 2]; 5] = [[0xff5f52, 0xffd27a], [0x2f7bf6, 0x8fe0ff], [0x8b4df5, 0xffb0dc], [0x159a6c, 0xc9ee7c], [0xe8468a, 0xffc2a1]];
#[derive(Default)]
struct Faces(HashMap<(usize, bool, u32), Arc<gpui::RenderImage>>);
impl gpui::Global for Faces {}
/// Made once for each pair, side and size: a handful for everyone.
fn dots(who: &str, size: f32, cx: &mut App) -> Arc<gpui::RenderImage> {
    let seed = bubble::seed(who);
    let (pair, falls, cells) = (seed % TONES.len(), seed % 2 == 1, (size / 1.5).round().max(4.0) as u32);
    cx.default_global::<Faces>().0.entry((pair, falls, cells)).or_insert_with(|| {
        // Three pixels to a dot: two of the screen's to a point, a dot and a half of point.
        let picture = image::RgbaImage::from_fn(cells * 3, cells * 3, |x, y| {
            let (x, y) = (x / 3, y / 3);
            let along = if falls { x + y } else { cells - 1 - x + y } as f32 / (2 * cells - 2) as f32 * 1.5 - 0.25;
            let c = TONES[pair][usize::from(along > crate::scenery::dither::bayer(x as usize % 4, y as usize % 4))];
            // The window takes them as BGRA.
            image::Rgba([c as u8, (c >> 8) as u8, (c >> 16) as u8, 255])
        });
        Arc::new(gpui::RenderImage::new(vec![image::Frame::new(picture)]))
    }).clone()
}

/// The face of a person: their picture round, or their two colours in dots.
pub fn avatar(who: &str, picture: &str, size: f32, l: &Look, cx: &mut App) -> AnyElement {
    let face = div().flex_none().size(px(size)).rounded_full().overflow_hidden().bg(l.ink.opacity(0.1));
    let image = match pictures::shot(picture, pictures::FACE, cx) { Shot::Ready(image, _) => image, Shot::Loading => return face.into_any_element(), Shot::Gone => dots(who, size, cx) };
    face.child(img(image).size(px(size)).object_fit(ObjectFit::Cover).rounded(px(size / 2.0))).into_any_element()
}
