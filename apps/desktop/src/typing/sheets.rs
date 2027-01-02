//! The documents at hand, as sheets of paper that stand behind the field, or behind the highest of its tabs: only their upper half is
//! seen, with the mark of the program of each. Under the pointer the pile comes apart and each mark makes its own movement; on one of them,
//! its mark goes to a corner and the sheet writes itself as a document of its kind. They are the ones that wait to be sent or,
//! with none, the ones the last answer brought and the ones it cites or names (`hand.rs`): these say how many citations are theirs, light them up in the
//! answer and open at the place they name. What is still on its way is a grey sheet that is written as it comes.
use crate::speech::tip::Named as _;
use super::{controls, tray::is_image};
use crate::cards::{Cited, document, files};
use crate::feel::{Moving, curve, ease_in_out, ease_out, mix, smooth, spring, tap, tint};
use crate::look::Look;
use crate::room::Room;
use bruh_core::{coming::Coming, outputs};
use gpui::{prelude::*, *};
use std::{path::{Path, PathBuf}, time::{Duration, Instant}};

mod leaf;
pub(crate) use leaf::{TALL as LEAF, leaf, still};

const WIDE: f32 = 56.0;
const TALL: f32 = 80.0;
/// What is seen of a sheet at rest: the rest of it is behind the field.
const SEEN: f32 = 42.0;
/// The one under the pointer comes out a little more, and there is air over it for its cross.
const LIFT: f32 = 16.0;
const HIGH: f32 = SEEN + LIFT + 14.0;
/// From the end of the field: past the round corner of the narrowest of its tabs.
const EDGE: f32 = 34.0;
/// From one sheet to the next, piled and apart.
const PILED: f32 = 20.0;
const APART: f32 = WIDE + 8.0;
/// The most of an answer that are drawn: its own cards have them all.
const MOST: usize = 10;
/// How long a mark moves, and how much later than the one before each begins.
const PLAY: f32 = 0.62;
const LATER: f32 = 0.05;
/// How long after it comes its mark says so, when the sheet has settled.
const SETTLED: f32 = 0.24;
/// How long a light takes to go down a sheet when nobody knows how much is left.
const WAVE: f32 = 1.8;
/// How long a sheet takes to write itself.
const WRITE: f32 = 0.95;

/// How far each sheet is from the one before, and how much all take, in a field so wide.
fn laid(n: usize, field: f32, apart: bool) -> (f32, f32) {
    let gaps = n.saturating_sub(1) as f32;
    let most = (if apart { field - 2.0 * EDGE } else { field * 0.45 } - WIDE).max(0.0);
    let step = if apart { APART } else { PILED }.min(most / gaps.max(1.0));
    (step, if n == 0 { 0.0 } else { WIDE + gaps * step })
}

struct Sheet { path: String, twin: usize, at: usize, up: Moving, right: Moving, lean: Moving, lift: Moving, pen: Moving, play: Option<Instant>, /* How much of a sheet to come it still is. */ wait: Moving, coming: Option<Coming> }
impl Sheet {
    fn is(&self, path: &str, twin: usize) -> bool { self.path == path && self.twin == twin }
    fn played(&self) -> f32 { self.play.map_or(0.0, |at| Instant::now().saturating_duration_since(at).as_secs_f32() / PLAY) }
}
#[derive(Default)]
struct Pile {
    all: Vec<Sheet>,
    near: bool,
    over: Option<(String, usize)>,
    /// When the first of the ones to come was seen: they all share one light.
    since: Option<Instant>,
    /// Looked for on the disk, and not there.
    gone: Vec<String>,
}
impl Pile {
    /// The pointer came to the pile: every mark moves, one after another.
    fn come(&mut self, near: bool) {
        if near && !self.near {
            let now = Instant::now();
            for (i, s) in self.all.iter_mut().enumerate() { if s.play.is_none() { s.play = Some(now + Duration::from_secs_f32(LATER * i as f32)); } }
        }
        self.near = near;
        if !near { self.over = None; }
    }
}

/// What stands there: its place in its list, its file and, if it is not here yet, how much of it is.
type Stands = (usize, String, Option<Coming>);
/// The last answer of the conversation in sight, once it is whole, and the documents it cites.
fn citing(room: &mut Room, cx: &App) -> (String, Vec<Cited>) {
    let Some(chat) = &room.chat else { return Default::default() };
    let (answer, mut cited): (String, Vec<Cited>) = room.desk.read(|s| s.chat(chat).filter(|_| !s.live.contains_key(chat)).and_then(|c| c.items.last()).filter(|i| !i.mine).map(|i| (i.id.clone(), crate::cards::cited(i, cx)))).unwrap_or_default();
    let named = super::hand::mentioned(room, &answer, &cited);
    cited.extend(named);
    (answer, cited)
}
/// All of them, and whether they wait to be sent.
fn standing(room: &Room, cited: &[Cited]) -> (Vec<Stands>, bool) {
    let late = |from: usize, all: &[Coming]| all.iter().enumerate().map(|(n, c)| (from + n, c.path().to_string_lossy().into_owned(), Some(c.clone()))).collect::<Vec<_>>();
    // Beside something that waits, what was brought would seem to go with it.
    let coming = &room.parts.typing.coming;
    if !room.files.is_empty() || !coming.is_empty() { return (room.files.iter().enumerate().filter(|(_, f)| !is_image(f) && !crate::sound::is_audio(f) && crate::outputs::asking(room) != Some(f.as_str())).map(|(n, f)| (n, f.clone(), None)).chain(late(room.files.len(), coming)).collect(), true); }
    let Some(chat) = &room.chat else { return (vec![], false) };
    let (brought, coming) = room.desk.read(|s| {
        let coming = s.coming.get(chat).cloned().unwrap_or_default();
        (match s.handed.get(chat) {
            Some(now) if !now.is_empty() => now.clone(),
            // What an answer brings now does not stand with what the one before it did.
            _ if !coming.is_empty() => vec![],
            _ => s.chat(chat).and_then(|c| c.items.last()).filter(|i| !i.mine).map(|i| i.files.clone()).unwrap_or_default(),
        }, coming)
    });
    let away = &room.parts.typing.put_away;
    let shown = |f: &String| { let p = Path::new(f); outputs::is_result(p) && !outputs::in_chat(p) && !away.contains(&(chat.clone(), f.clone())) };
    let more: Vec<String> = cited.iter().map(|c| c.path.clone()).filter(|p| !brought.contains(p)).collect();
    let here: Vec<Stands> = brought.into_iter().chain(more).filter(shown).enumerate().map(|(n, f)| (n, f, None)).collect();
    let late = late(here.len(), &coming);
    (here.into_iter().chain(late).take(MOST).collect(), false)
}

/// How much of the end of the conversation the pile covers: how high it stands and how far it comes from the right of the field.
#[derive(Default, Clone, Copy, PartialEq)]
pub struct Cover { pub high: f32, pub reach: f32 }
impl Cover {
    /// What is in the middle of a field so wide goes up by this much to be clear of the pile.
    pub fn over_middle(&self, field: f32, half: f32) -> f32 { if self.reach > 0.0 && self.reach > field / 2.0 - half { SEEN + LIFT } else { 0.0 } }
}
/// The conversation makes room for it at its very end, and it was drawn before: it is told.
fn covers(room: &mut Room, now: Cover, cx: &mut Context<Room>) {
    if room.parts.typing.cover == now { return; }
    room.parts.typing.cover = now;
    let me = cx.entity().downgrade();
    cx.defer(move |cx| { let _ = me.update(cx, |_, cx| cx.notify()); });
}
/// It floats over the conversation and takes no height: a strip of its own would cut the words all across, for a corner. It ends
/// where what is under it begins.
pub fn view(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let kept = window.use_keyed_state("sheets", cx, |_, _| Pile::default());
    let (answer, cited) = citing(room, cx);
    let (files, mine) = standing(room, &cited);
    // Its citation is under the pointer, up in the answer.
    let named = if mine || cited.is_empty() { None } else { crate::speech::webs::rested(&answer, window, cx).map(|p| p.to_string_lossy().into_owned()) };
    let empty = kept.read(cx).all.is_empty();
    if files.is_empty() && empty { covers(room, Cover::default(), cx); return None; }
    let field = f32::from(room.parts.typing.composer_at.get().size.width).max(280.0);
    let still = cx.reduce_motion();
    let (moving, zone, cover) = kept.update(cx, |k, _| {
        let mut wanted: Vec<(usize, String, usize, Option<Coming>)> = vec![];
        for (n, path, coming) in files {
            if coming.is_some() { k.gone.retain(|g| *g != path); }
            if k.gone.contains(&path) { continue; }
            // The disk is asked once, when it comes.
            if coming.is_none() && !k.all.iter().any(|s| s.path == path) && !Path::new(&path).exists() { k.gone.push(path); continue; }
            let twin = wanted.iter().filter(|w| w.1 == path).count();
            wanted.push((n, path, twin, coming));
        }
        let many = wanted.len();
        if many == 0 { (k.near, k.over) = (false, None); }
        let awaited = wanted.iter().any(|w| w.3.is_some());
        if awaited { k.since.get_or_insert_with(Instant::now); } else { k.since = None; }
        // While some are on their way they stand apart, so that each is seen coming; then they gather.
        let apart = k.near || awaited;
        let (step, now) = laid(many, field, apart);
        for s in &mut k.all { if !wanted.iter().any(|w| s.is(&w.1, w.2)) { if still { s.up.jump(0.0) } else { s.up.to(0.0, smooth(0.22)) } } }
        for (i, (n, path, twin, coming)) in wanted.iter().enumerate() {
            let right = EDGE + (many - 1 - i) as f32 * step;
            let lean = if apart || many == 1 { 0.0 } else { (i as f32 / (many - 1) as f32 - 0.5) * 0.16 };
            let lift = if k.over.as_ref().is_some_and(|o| o.0 == *path && o.1 == *twin) || named.as_ref() == Some(path) { 1.0 } else { 0.0 };
            let at = k.all.iter().position(|s| s.is(path, *twin)).unwrap_or_else(|| {
                k.all.push(Sheet { path: path.clone(), twin: *twin, at: *n, up: Moving::new(0.0), right: Moving::new(right), lean: Moving::new(lean), lift: Moving::new(0.0), pen: Moving::new(0.0), wait: Moving::new(if coming.is_some() { 1.0 } else { 0.0 }), coming: None,
                    // What the user attaches says that it is there, once, when it settles.
                    play: (mine && coming.is_none()).then(|| Instant::now() + Duration::from_secs_f32(SETTLED)) });
                k.all.len() - 1
            });
            let s = &mut k.all[at];
            s.at = *n;
            // It came: its mark takes its colour and moves once.
            if s.coming.is_some() && coming.is_none() { s.play = Some(Instant::now() + Duration::from_secs_f32(SETTLED)); }
            s.coming = coming.clone();
            let goals = [(&mut s.up, 1.0, spring(0.42, 0.24)), (&mut s.right, right, spring(0.34 + 0.02 * i as f32, 0.2)), (&mut s.lean, lean, spring(0.36, 0.2)), (&mut s.lift, lift, spring(0.28, 0.3))];
            for (m, goal, how) in goals { if still { m.jump(goal) } else { m.to(goal, how) } }
            // It writes at the pace of a hand, and what was written goes at once.
            let late = if s.coming.is_some() { 1.0 } else { 0.0 };
            if still { s.wait.jump(late) } else { s.wait.to(late, smooth(0.34)) }
            if let Some(c) = &s.coming { let part = c.part().unwrap_or(0.0); if still { s.pen.jump(part) } else { s.pen.to(part, smooth(0.3)) } }
            else if still { s.pen.jump(lift) } else if lift > 0.0 { s.pen.ease(1.0, WRITE, ease_in_out) } else { s.pen.ease(0.0, 0.2, ease_out) }
            if still || s.played() >= 1.0 { s.play = None; }
        }
        k.all.retain(|s| s.up.goal() > 0.0 || s.up.moving());
        // Each lies over the one before it.
        k.all.sort_by_key(|s| s.at);
        let cover = if many == 0 { Cover::default() } else { Cover { high: SEEN + if awaited { LIFT } else { 0.0 }, reach: EDGE + now } };
        // How much has come is only known by looking.
        let moving = awaited || k.all.iter().any(|s| s.play.is_some() || [s.up, s.right, s.lean, s.lift, s.pen, s.wait].iter().any(Moving::moving));
        (moving, now, cover)
    });
    covers(room, cover, cx);
    if moving { window.request_animation_frame(); }
    let k = kept.read(cx);
    let near = k.near;
    let high = SEEN + if near || k.since.is_some() { LIFT + 6.0 } else { 0.0 };
    let light = k.since.map(|t| (t.elapsed().as_secs_f32() / WAVE).fract()).filter(|_| !still);
    let mut faces: Vec<Face> = k.all.iter().map(|s| Face {
        path: s.path.clone(), twin: s.twin, at: s.at, up: s.up.value(), right: s.right.value(), lean: s.lean.value(), lift: s.lift.value(), pen: s.pen.value(), hot: k.over.as_ref().is_some_and(|o| s.is(&o.0, o.1)), leaves: s.up.goal() == 0.0, play: s.played().clamp(0.0, 1.0), wait: s.wait.value().clamp(0.0, 1.0), coming: s.coming.clone(), light,
    }).collect();
    // The one under the pointer comes to the front, whole.
    faces.sort_by_key(|f| f.hot || named.as_ref() == Some(&f.path));
    let drawn: Vec<AnyElement> = faces.into_iter().map(|f| { let of = cited.iter().find(|c| !mine && c.path == f.path).cloned(); sheet(f, mine, of.map(|c| (answer.clone(), c)), &kept, cx) }).collect();
    let pile = kept.clone();
    // The sheets keep the pointer from what is under them, so the pile looks for it by itself.
    let feel = canvas(|_, _, _| (), move |b, _, window, _| {
        let left = pile.clone();
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| if phase == DispatchPhase::Capture {
            let near = b.contains(&e.position);
            if pile.read(cx).near != near { pile.update(cx, |k, cx| { k.come(near); cx.notify(); }); }
        });
        window.on_mouse_event(move |_: &MouseExitEvent, _, _, cx| if left.read(cx).near { left.update(cx, |k, cx| { k.come(false); cx.notify(); }); });
    }).size_full();
    // It ends where the tab or the field begins: they are only a breath of ink, and what went on under it would be seen.
    Some(div().absolute().left_0().right_0().bottom(relative(1.0)).h(px(HIGH)).overflow_hidden()
        .when(zone > 0.0, |d| d.child(div().absolute().bottom_0().right(px(EDGE - 6.0)).w(px(zone + 12.0)).h(px(high)).block_mouse_except_scroll().child(feel)))
        .children(drawn).into_any_element())
}

struct Face { path: String, twin: usize, at: usize, up: f32, right: f32, lean: f32, lift: f32, pen: f32, play: f32, wait: f32, coming: Option<Coming>, light: Option<f32>, hot: bool, leaves: bool }
/// What is said of its citations: «3 citas», «3 citas · 1 no coincide».
fn counted(c: &Cited) -> String {
    if c.places == 0 { return t!("Mencionado").to_owned(); }
    let all = if c.places == 1 { t!("1 cita").to_owned() } else { tf!("{n} citas", n = c.places) };
    match c.wrong { 0 => all, 1 => format!("{all} · {}", t!("1 no coincide")), n => format!("{all} · {}", tf!("{n} no coinciden", n = n)) }
}
fn sheet(f: Face, mine: bool, cited: Option<(String, Cited)>, kept: &Entity<Pile>, cx: &mut Context<Room>) -> AnyElement {
    let (path, n) = (PathBuf::from(&f.path), f.at);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let key = SharedString::from(format!("sheet {} {}", f.twin, f.path));
    let out = f.lift.max(f.wait);
    let top = HIGH - (SEEN + LIFT * out) * f.up;
    let late = f.coming.is_some();
    let said = format!("{} · {}", files::middle(&name, 44), f.coming.as_ref().map_or_else(|| cited.as_ref().map_or_else(|| files::facts(&path), |c| counted(&c.1)), |c| super::coming::said(c, mine)));
    let label = SharedString::from(if late { said.clone() } else if mine { tf!("Adjunto: {name}", name = name) } else if let Some(c) = &cited { format!("{name}, {}", counted(&c.1)) } else { tf!("Documento de la respuesta: {name}", name = name) });
    let (click, pile, me) = (path.clone(), kept.clone(), (f.path.clone(), f.twin));
    let (goes, lights) = (cited.as_ref().map(|c| c.1.url.clone()), cited.as_ref().map(|c| (c.0.clone(), path.clone())));
    // One that does not agree is seen without looking for it, on the corner no other sheet covers, as long as its own is not being read.
    let alarm = cited.as_ref().is_some_and(|c| c.1.wrong > 0).then(|| { let l = Look::of(cx); div().absolute().left(px(-5.0)).top(px(-3.0)).size(px(16.0)).rounded_full().bg(l.ink).opacity(1.0 - out).flex().items_center().justify_center().child(controls::sym("triangle-alert", 10.0, l.paper)) });
    let face = div().id(("sheet-face", n)).size_full().when(!late, |d| d.cursor_pointer()).child(paper(&path, f.lean, f.play, Hand { lift: f.lift, pen: f.pen, wait: f.wait, light: f.light.filter(|_| f.coming.as_ref().is_some_and(|c| c.part().is_none())) }, Cut::PILE, cx)).aria_label(label)
        // Its name goes over where the sheet ends up, not over where it was when the pointer came: it would hide its mark and its cross.
        // Short of the foot, which is never seen: what is over 90 points tall says its name by the pointer.
        .when(f.hot, |d| d.child(div().absolute().left_0().right_0().bottom(px(20.0)).top(px(-LIFT * (1.0 - out) - 3.0)).says(said, "")))
        .on_click(move |_, window, cx| {
            if late { return; }
            // What waits to be sent is shown in its folder, as it was; what was brought opens as its card does.
            if mine { return cx.reveal_path(&click); }
            // One it cites, at the place it names.
            if let Some(url) = &goes { return crate::cards::go(url, None, window, cx); }
            if !crate::outputs::beside(&click, window, cx) { if document::readable(&click) { crate::cards::read(click.clone(), window, cx) } else { files::open(&click, cx) } }
        });
    // What is being downloaded for an answer is not stopped from here.
    let off = (f.hot && !f.leaves && (mine || !late)).then(|| {
        let (gone, coming) = (f.path.clone(), f.coming.clone());
        // Over its folded corner, away from its mark. And no higher than the sheet, where its name is said.
        div().absolute().top(px(-2.0)).right(px(-6.0)).on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(tap(("sheet-off", n), move |p, _, _| div().size(px(18.0 * p.scale)).rounded(crate::look::corner::SMALL).bg(black().opacity(0.72 + 0.18 * p.light)).flex().items_center().justify_center().child(controls::sym("x", 11.0, white()))).size(px(18.0))
                .says(t!("Quitar"), "").aria_label(SharedString::from(tf!("Quitar {name}", name = name)))
                .on_click(cx.listener(move |room, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(c) = &coming { super::coming::forget(room, c); }
                    else if mine { if room.files.get(n) == Some(&gone) { room.files.remove(n); } }
                    else if let Some(chat) = room.chat.clone() { room.parts.typing.put_away.insert((chat, gone.clone())); }
                    cx.notify();
                })))
    });
    div().id(key).absolute().right(px(f.right)).top(px(top)).w(px(WIDE)).h(px(TALL)).when(!f.leaves, |d| d.block_mouse_except_scroll())
        .on_hover(move |on, _, cx| { if let Some((answer, path)) = &lights { crate::speech::webs::point_at_file(answer, on.then_some(path.as_path()), cx); } pile.update(cx, |k, cx| {
            if *on { k.over = Some(me.clone()); } else if k.over.as_ref() == Some(&me) { k.over = None; }
            cx.notify();
        }) })
        .child(if late { face.into_any_element() } else { files::menu(face, path).into_any_element() }).children(alarm).children(off).into_any_element()
}

/// The mark of the program a document is of, and what it does under the pointer.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Sign { Pdf, Word, Excel, Slides, Letters }
fn sign(path: &Path) -> Sign {
    match path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default().as_str() {
        "pdf" => Sign::Pdf, "doc" | "docx" | "docm" | "dotx" => Sign::Word, "xls" | "xlsx" | "xlsm" => Sign::Excel, "ppt" | "pptx" | "pptm" => Sign::Slides, _ => Sign::Letters,
    }
}
/// The logo of its program, if it has one here.
pub(crate) fn logo(path: &Path) -> Option<&'static str> {
    Some(match sign(path) { Sign::Pdf => "formats/pdf.svg", Sign::Word => "formats/word.svg", Sign::Excel => "formats/excel.svg", Sign::Slides => "formats/powerpoint.svg", Sign::Letters => return None })
}
/// Where the mark is at `t`, from 0 to 1: moved, turned and grown. At both ends it is at rest.
fn gesture(sign: Sign, t: f32) -> (f32, f32, f32, f32) {
    use std::f32::consts::{PI, TAU};
    if t <= 0.0 || t >= 1.0 { return (0.0, 0.0, 0.0, 1.0); }
    let (hop, calm) = ((t * PI).sin(), 1.0 - t);
    match sign {
        // It swings as a label that hangs.
        Sign::Pdf => (0.0, -1.5 * hop, 0.30 * (t * TAU * 1.5).sin() * calm, 1.0 + 0.08 * hop),
        // From left to right and back, as one writes.
        Sign::Word => (3.0 * (t * TAU).sin() * calm, -1.5 * hop, 0.10 * (t * TAU).sin(), 1.0),
        // A cell that is chosen.
        Sign::Excel => (0.0, 0.0, 0.0, 1.0 + 0.24 * (t * TAU).sin() * calm),
        // The cake goes round once.
        Sign::Slides => (0.0, 0.0, TAU * curve(0.4, 0.0, 0.1, 1.0)(t), 1.0 - 0.10 * hop),
        Sign::Letters => (0.0, -3.5 * hop, 0.0, 1.0),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tone { Ink, Faint, Own }
struct Stroke { from: (f32, f32), to: (f32, f32), wide: f32, tone: Tone }
impl Stroke { /// What it takes of the time. The lines of a table are ruled fast: what matters is what goes in it.
    fn long(&self) -> f32 { (self.to.0 - self.from.0).hypot(self.to.1 - self.from.1).max(0.1) * if self.tone == Tone::Faint { 0.3 } else { 1.0 } } }
/// What a document of that kind has written, in the order a hand would do it: the columns of a paper, the paragraphs of a letter, the cells
/// of a table, the bars of a slide, the steps of what is code.
fn written(path: &Path) -> Vec<Stroke> {
    let row = |x: f32, y: f32, to: f32, tone: Tone| Stroke { from: (x, y), to: (to, y), wide: 2.0, tone };
    let title = Stroke { from: (25.0, 12.0), to: (39.0, 12.0), wide: 3.0, tone: Tone::Own };
    let end = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match end.as_str() {
        "pdf" | "epub" => std::iter::once(title).chain([(8.0, 26.0), (30.0, 48.0)].into_iter().flat_map(|(x, to)| (0..6).map(move |i| row(x, 24.0 + 5.0 * i as f32, if i == 3 { to - 6.0 } else { to }, Tone::Ink)))).collect(),
        "xls" | "xlsx" | "xlsm" | "ods" | "csv" | "tsv" | "numbers" => {
            let thin = |from, to| Stroke { from, to, wide: 1.0, tone: Tone::Faint };
            let mut all: Vec<Stroke> = (0..5).map(|i| 22.0 + 8.0 * i as f32).map(|y| thin((8.0, y), (48.0, y))).collect();
            all.extend((0..4).map(|i| 8.0 + 40.0 / 3.0 * i as f32).map(|x| thin((x, 22.0), (x, 54.0))));
            for r in 0..4 { for c in 0..3 { let x = 8.0 + 40.0 / 3.0 * c as f32 + 3.0; all.push(row(x, 26.0 + 8.0 * r as f32, x + [7.5, 5.0, 6.5][(r + c) % 3], if r == 0 { Tone::Own } else { Tone::Ink })); } }
            all
        }
        "ppt" | "pptx" | "pptm" | "odp" | "key" => {
            let mut all = vec![title, Stroke { from: (8.0, 53.0), to: (48.0, 53.0), wide: 1.0, tone: Tone::Ink }];
            all.extend([(14.0, 42.0), (23.5, 34.0), (33.0, 38.0), (42.5, 25.0)].map(|(x, y)| Stroke { from: (x, 52.0), to: (x, y), wide: 6.0, tone: Tone::Own }));
            all
        }
        "html" | "htm" | "ics" | "svg" => [(8.0, 30.0), (14.0, 40.0), (20.0, 46.0), (20.0, 36.0), (14.0, 26.0), (8.0, 18.0)].into_iter().enumerate().map(|(i, (x, to))| row(x, 24.0 + 5.5 * i as f32, to, if x == 14.0 { Tone::Own } else { Tone::Ink })).collect(),
        // Two paragraphs, the last line of each short.
        _ => std::iter::once(title).chain([(24.0, 48.0), (29.5, 46.0), (35.0, 30.0), (43.0, 48.0), (48.5, 40.0), (54.0, 47.0)].map(|(y, to)| row(8.0, y, to, Tone::Ink))).collect(),
    }
}

/// How a sheet is being written: under the pointer, or as it comes; and where the light goes down it when nobody knows how much is left.
struct Hand { lift: f32, pen: f32, wait: f32, light: Option<f32> }
/// How a sheet is cut: `k` times the size of the ones of the pile, so tall, where its mark is and how much larger, and its words at rest.
/// The pile leaves its foot behind the field and the right of each under the next one; a leaf is seen whole, and small.
#[derive(Clone, Copy)]
struct Cut { k: f32, tall: f32, mark: (f32, f32), /** The logos, and the labels, that fill their square. */ grown: (f32, f32), words: [(f32, f32); 3], /** Its mark leaves its place to what is written. */ gives: bool }
impl Cut { const PILE: Cut = Cut { k: 1.0, tall: TALL, mark: (22.0, 23.0), grown: (1.0, 1.0), words: [(41.0, 36.0), (47.0, 40.0), (53.0, 30.0)], gives: true }; }
/// The sheet itself, leaning `lean` from its foot, and its mark, which leans with it.
fn paper(path: &Path, lean: f32, play: f32, hand: Hand, cut: Cut, cx: &App) -> Div {
    let Cut { k, tall, words, .. } = cut;
    let Hand { lift, pen, wait, light } = hand;
    let l = Look::of(cx);
    let dark = l.paper.l < 0.5;
    let (ground, line, edge): (Hsla, Hsla, Hsla) = if dark { (tint(rgb(0x3A3A3D).into(), rgb(0x47474B).into(), lift), white().opacity(0.13), white().opacity(0.20)) } else { (white(), black().opacity(0.10), black().opacity(0.16)) };
    let color: Hsla = files::colors(path).map_or(l.soft, |(light, deep)| rgb(if dark { light } else { deep }).into());
    // Until it is here it is of nobody's colour.
    let (ground, color) = (tint(ground, if dark { rgb(0x313133) } else { rgb(0xF3F3F4) }.into(), wait), tint(color, l.ink.opacity(0.36), wait));
    let open = lift.max(wait).clamp(0.0, 1.0);
    // So small, what a document has would be a smudge: a leaf writes its words again, under its mark.
    let text = if cut.gives { written(path) } else { words.map(|(y, long)| Stroke { from: (8.0, y), to: (8.0 + long, y), wide: 2.0, tone: Tone::Ink }).into() };
    let (inked, near, gone) = (l.ink.opacity(0.42), open, if cut.gives { open } else { 0.0 });
    let turned = move |x: f32, y: f32| { let (x, y) = (x - WIDE / 2.0, y - tall); (k * (WIDE / 2.0 + x * lean.cos() - y * lean.sin()), k * (tall + x * lean.sin() + y * lean.cos())) };
    let drawn = canvas(|_, _, _| (), move |b: Bounds<Pixels>, _, window, _| {
        let p = |x: f32, y: f32| { let (x, y) = turned(x, y); point(b.origin.x + px(x), b.origin.y + px(y)) };
        let (c, fold) = (7.0, 14.0);
        let outline = |path: &mut PathBuilder| {
            path.move_to(p(c, 0.0)); path.line_to(p(WIDE - fold, 0.0)); path.line_to(p(WIDE, fold)); path.line_to(p(WIDE, tall)); path.line_to(p(0.0, tall)); path.line_to(p(0.0, c)); path.curve_to(p(c, 0.0), p(0.0, 0.0)); path.close();
        };
        // A shadow that leans too, which those of the system do not: wide and faint, then narrow.
        for (wide, much) in [(7.0, 0.025), (4.0, 0.04), (2.0, 0.05)] {
            let mut path = PathBuilder::stroke(px(wide * k));
            outline(&mut path);
            if let Ok(path) = path.build() { window.paint_path(path, black().opacity(much * if dark { 2.4 } else { 1.0 })); }
        }
        let mut body = PathBuilder::fill();
        outline(&mut body);
        if let Ok(path) = body.build() { window.paint_path(path, ground); }
        // Under the pointer it writes what a document of its kind has, one stroke after another.
        // It comes and goes with the mark: when that one grows back, nothing is left under it.
        let shown = near * near;
        // What is to be written, in a breath of ink.
        if wait > 0.0 { for s in &text {
            let lit = light.map_or(0.0, |t| { let far = (s.from.1 - mix(-6.0, SEEN + LIFT + 10.0, t)) / 12.0; (-far * far).exp() });
            let mut path = PathBuilder::stroke(px(s.wide * k));
            path.move_to(p(s.from.0, s.from.1)); path.line_to(p(s.to.0, s.to.1));
            if let Ok(path) = path.build() { window.paint_path(path, tint(line, inked, lit * 0.9).opacity(wait * wait)); }
        } }
        let mut left = pen * text.iter().map(Stroke::long).sum::<f32>();
        for s in &text {
            if left <= 0.0 { break; }
            let t = (left / s.long()).min(1.0);
            left -= s.long();
            let tip = p(mix(s.from.0, s.to.0, t), mix(s.from.1, s.to.1, t));
            let mut path = PathBuilder::stroke(px(s.wide * k));
            path.move_to(p(s.from.0, s.from.1)); path.line_to(tip);
            if let Ok(path) = path.build() { let tone = match s.tone { Tone::Ink => inked, Tone::Faint => line, Tone::Own => color }; window.paint_path(path, tone.opacity(shown)); }
            // The point of the pen, while it writes.
            if t < 1.0 && pen < 1.0 { window.paint_quad(fill(Bounds::centered_at(tip, size(px(3.0 * k), px(3.0 * k))), color.opacity(shown)).corner_radii(px(1.5 * k))); }
        }
        // At rest, the first of its words, that go on behind.
        for (y, long) in words {
            let mut row = PathBuilder::stroke(px(2.0 * k));
            row.move_to(p(8.0, y)); row.line_to(p(8.0 + long, y));
            if let Ok(path) = row.build() { window.paint_path(path, line.opacity(1.0 - gone)); }
        }
        let mut flap = PathBuilder::fill();
        flap.move_to(p(WIDE - fold, 0.0)); flap.line_to(p(WIDE - fold, fold - 4.0)); flap.curve_to(p(WIDE - fold + 4.0, fold), p(WIDE - fold, fold)); flap.line_to(p(WIDE, fold)); flap.close();
        if let Ok(path) = flap.build() { window.paint_path(path, line); }
        let mut rim = PathBuilder::stroke(px(1.0));
        outline(&mut rim);
        if let Ok(path) = rim.build() { window.paint_path(path, edge); }
    }).absolute().inset_0();
    let kind = sign(path);
    let (dx, dy, turn, grown) = gesture(kind, play);
    // Under the pointer the mark goes small to the corner and leaves the sheet to what is written.
    let (x, y) = turned(mix(cut.mark.0, 13.5, gone), mix(cut.mark.1, 12.0, gone));
    let grown = grown * mix(1.0, if kind == Sign::Pdf { 0.62 } else { 0.58 }, gone);
    let size_of = k * if matches!(kind, Sign::Pdf | Sign::Letters) { cut.grown.1 } else { cut.grown.0 };
    let side = size_of * if kind == Sign::Pdf { 33.0 } else { 27.0 };
    let mark = if let Some(file) = logo(path) { svg().path(file).size(px(side)).flex_none().text_color(color).with_transformation(Transformation::rotate(radians(lean + turn)).with_scaling(size(grown, grown))).into_any_element() } else {
        let label = size_of * grown;
        // With no logo of its own, its letters on a label like the one of the PDF: a small sheet on a sheet says nothing.
        match files::tag(path) {
            Some(letters) => div().size(px(side)).flex().items_center().justify_center().child(div().flex_none().h(px(17.0 * label)).min_w(px(17.0 * label)).px(px(4.0 * label)).flex().items_center().justify_center().rounded(px(4.0 * label)).bg(color)
                .text_size(px(10.5 * label)).line_height(px(17.0 * label)).font_weight(FontWeight::EXTRA_BOLD).text_color(ground).child(letters)).into_any_element(),
            None => files::portrait(path, side, cx),
        }
    };
    div().relative().size_full().child(drawn).child(div().absolute().left(px(x - side / 2.0 + dx * k)).top(px(y - side / 2.0 + dy * k)).size(px(side)).child(mark))
}

#[cfg(test)]
mod tests {
    use super::{APART, Cover, EDGE, LIFT, SEEN, Sign, WIDE, gesture, laid, sign, written};
    use std::path::Path;
    #[test]
    fn the_pile_never_takes_more_than_its_part_of_the_field() {
        for field in [280.0_f32, 356.0, 660.0] { for n in 1..=10 { for apart in [false, true] {
            let (step, all) = laid(n, field, apart);
            assert!(step >= 0.0 && all <= if apart { field - 2.0 * EDGE } else { (field * 0.45).max(WIDE) } + 0.01, "{n} in {field}");
        } } }
        assert_eq!(laid(3, 660.0, true).0, APART);
        assert_eq!(laid(0, 660.0, true).1, 0.0);
    }
    #[test]
    fn the_arrow_of_the_chat_moves_only_for_a_pile_that_reaches_it() {
        let cover = |n, field, apart| Cover { high: SEEN, reach: EDGE + laid(n, field, apart).1 }.over_middle(field, 24.0);
        assert_eq!((cover(2, 560.0, false), cover(3, 660.0, true)), (0.0, 0.0));
        assert_eq!((cover(6, 660.0, true), cover(8, 328.0, false)), (SEEN + LIFT, SEEN + LIFT));
        assert_eq!(Cover::default().over_middle(0.0, 24.0), 0.0);
    }
    #[test]
    fn each_mark_ends_where_it_began() {
        for s in [Sign::Pdf, Sign::Word, Sign::Excel, Sign::Slides, Sign::Letters] {
            for t in [0.0, 1.0] { assert_eq!(gesture(s, t), (0.0, 0.0, 0.0, 1.0)); }
            // Nor does it jump on the way in or out.
            let far = |t: f32| { let (x, y, r, k) = gesture(s, t); x.abs() + y.abs() + r.sin().abs() + (k - 1.0).abs() };
            assert!(far(0.004) < 0.15 && far(0.996) < 0.15, "{s:?}");
            assert_ne!(gesture(s, 0.3), (0.0, 0.0, 0.0, 1.0));
        }
        assert_eq!((sign(Path::new("a.PDF")), sign(Path::new("b.xlsx")), sign(Path::new("c.csv"))), (Sign::Pdf, Sign::Excel, Sign::Letters));
    }
    #[test]
    fn what_is_written_stays_on_the_sheet_and_clear_of_the_mark() {
        for name in ["a.pdf", "a.docx", "a.xlsx", "a.pptx", "a.csv", "a.md", "a.html", "a.odt"] {
            let all = written(Path::new(name));
            assert!(all.len() > 4, "{name}");
            for s in all { for (x, y) in [s.from, s.to] {
                assert!((7.0..=WIDE - 7.0).contains(&x) && y <= SEEN + LIFT, "{name} {x} {y}");
                assert!(y >= 20.0 || x >= 24.0, "{name} runs into its mark");
            } }
        }
    }
}
