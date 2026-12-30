//! The film editor (`FilmEditor.swift`): the film on top and its clips under it, to put them in order, trim, split and join
//! them. Also the video of a single piece, played where it is on the canvas. The cut itself is `bruh_system::film`.
mod draw;
mod line;
#[cfg(feature = "puppet")]
mod puppet;
#[cfg(feature = "puppet")]
pub use puppet::order;
pub use draw::draw;

use crate::room::Room;
use bruh_core::{board::{Kind, Piece, Shot, film as math, store as boards}, model::id};
use bruh_system::{chime::Chime, film::{self, Cut, FADES, Frame, Job, Player, Span, Take}};
use gpui::*;
use std::{collections::HashMap, path::PathBuf, sync::{Arc, atomic::{AtomicBool, AtomicU32, Ordering}}, time::Duration};

/// Something that plays, with the last picture it gave.
pub struct Reel { player: Player, pub shown: Option<Arc<RenderImage>>, pub playing: bool, pub time: f64, length: f64, /// Looks left for a picture after being moved while still.
    waiting: u8 }

pub enum Drag {
    Trim { id: String, first: bool, x: f32, old: (f64, f64), now: (f64, f64) },
    Move { id: String, x: f32, by: f32, moved: bool },
    Scrub,
    Loud,
}
struct Strip { of: (PathBuf, i64, i64, usize), pictures: Vec<Arc<RenderImage>>, _making: Task<()> }

#[derive(Default)]
pub struct State {
    /// The film that is open.
    piece: Option<String>,
    job: Option<Job>,
    pub cut: Option<Arc<Cut>>,
    pub reel: Option<Reel>,
    pub trouble: String,
    making: Option<Task<()>>,
    /// Seconds of each video file, read once.
    lengths: HashMap<PathBuf, f64>,
    strips: HashMap<String, Strip>,
    pub picked: Option<String>,
    pub drag: Option<Drag>,
    /// Where the timeline, the ruler's zero and the volume are in the window.
    pub line: ScrollHandle,
    pub zero: f32,
    pub volume: Bounds<Pixels>,
    /// From zero to a thousand while it is being exported, and how to stop it.
    saving: Option<(Arc<AtomicBool>, Arc<AtomicU32>, Task<()>)>,
    /// The video of a piece playing on the canvas.
    pub inline: Option<(String, Reel)>,
    ticking: Option<Task<()>>,
}
impl State {
    pub fn exporting(&self) -> Option<f64> { self.saving.as_ref().map(|s| f64::from(s.1.load(Ordering::Relaxed)) / 1000.0) }
    pub fn time(&self) -> f64 { self.reel.as_ref().map_or(0.0, |r| r.time) }
    pub fn playing(&self) -> bool { self.reel.as_ref().is_some_and(|r| r.playing) }
    fn cancel(&mut self) { if let Some((stop, ..)) = self.saving.take() { stop.store(true, Ordering::Relaxed); } }
}

/// The middle of a picture with the shape of its place. One that spills over it loses its round corners.
fn cropped(f: Frame, shape: f64) -> Option<Arc<RenderImage>> {
    let (w, h) = (f64::from(f.width), f64::from(f.height));
    let (cw, ch) = (w.min(h * shape).round().max(1.0) as u32, h.min(w / shape).round().max(1.0) as u32);
    let whole = image::RgbaImage::from_raw(f.width, f.height, f.bgra)?;
    let part = image::imageops::crop_imm(&whole, (f.width - cw.min(f.width)) / 2, (f.height - ch.min(f.height)) / 2, cw, ch).to_image();
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(part)])))
}
fn picture(f: Frame) -> Option<Arc<RenderImage>> { Some(Arc::new(RenderImage::new(vec![image::Frame::new(image::RgbaImage::from_raw(f.width, f.height, f.bgra)?)]))) }

/// The open film, when the canvas is showing one.
pub fn open(room: &Room) -> Option<&Piece> {
    let s = room.parts.canvas.studio.as_ref()?;
    s.board.piece(&s.open.as_ref()?.piece).filter(|p| p.kind == Kind::Film)
}
/// The clips that have their file, with it. The others are still to be created.
pub fn shots(room: &Room, film: &Piece) -> Vec<(Shot, PathBuf, bool)> {
    let Some(s) = &room.parts.canvas.studio else { return vec![] };
    let folder = boards::folder(&s.home, &s.board.id);
    film.shots.iter().filter_map(|shot| {
        let clip = s.board.piece(&shot.piece)?;
        Some((shot.clone(), folder.join(clip.file.as_ref()?), clip.kind != Kind::Video))
    }).collect()
}
fn whole(room: &Room, shot: &Shot, path: &PathBuf, still: bool) -> f64 {
    if still { return math::LONGEST_STILL; }
    let said = || room.parts.canvas.studio.as_ref().and_then(|s| s.board.piece(&shot.piece)).map_or(6.0, |c| c.seconds as f64);
    room.parts.canvas.ui.film.lengths.get(path).copied().unwrap_or_else(said)
}
/// What is used of a clip, with what is being trimmed now.
pub fn range(room: &Room, shot: &Shot, path: &PathBuf, still: bool) -> (f64, f64) {
    if let Some(Drag::Trim { id, now, .. }) = &room.parts.canvas.ui.film.drag { if *id == shot.id { return *now; } }
    math::range(shot.from, shot.to, whole(room, shot, path, still), still)
}
pub fn spans(room: &Room, shots: &[(Shot, PathBuf, bool)]) -> Vec<Span> {
    math::spans(&shots.iter().map(|(s, p, still)| { let r = range(room, s, p, *still); (s.id.clone(), (r.1 - r.0).max(0.2), if FADES { s.fade.unwrap_or(0.0) } else { 0.0 }) }).collect::<Vec<_>>())
}
fn job(room: &Room, film: &Piece) -> Job {
    let s = room.parts.canvas.studio.as_ref().unwrap();
    Job { takes: shots(room, film).into_iter().map(|(s, path, still)| Take { id: s.id, path, still, from: s.from, to: s.to, fade: s.fade.unwrap_or(0.0), mute: s.mute }).collect(),
        ratio: film.ratio.clone(), music: film.music.as_ref().map(|m| boards::folder(&s.home, &s.board.id).join(m)), loud: film.loud.unwrap_or(0.6) }
}

/// Keeps what plays as what is on screen asks: made again, stopped or gone.
pub fn sync(room: &mut Room, shown: bool, cx: &mut Context<Room>) {
    // The video of a piece stops when it is no longer on the canvas to be seen.
    let gone = room.parts.canvas.ui.film.inline.as_ref().is_some_and(|(id, _)| !shown || room.parts.canvas.studio.as_ref().is_none_or(|s| s.open.is_some() || s.board.piece(id).is_none_or(|p| p.file.is_none() || p.hidden)));
    if gone { if let Some((_, mut reel)) = room.parts.canvas.ui.film.inline.take() { forget(&mut reel.shown, cx); } }
    let film = open(room).filter(|_| shown).cloned();
    let state = &mut room.parts.canvas.ui.film;
    let Some(film) = film else {
        if state.piece.is_some() {
            state.cancel();
            if let Some(mut reel) = state.reel.take() { forget(&mut reel.shown, cx); }
            for (_, s) in state.strips.drain() { for p in s.pictures { cx.drop_image(p, None); } }
            (state.piece, state.job, state.cut, state.making, state.picked, state.drag, state.trouble) = (None, None, None, None, None, None, String::new());
        }
        return;
    };
    if state.piece.as_deref() != Some(&film.id) { (state.piece, state.job, state.cut, state.reel, state.picked) = (Some(film.id.clone()), None, None, None, None); state.line = ScrollHandle::new(); }
    let next = job(room, &film);
    strips(room, &film, cx);
    let state = &mut room.parts.canvas.ui.film;
    if state.job.as_ref() == Some(&next) { return; }
    state.job = Some(next.clone());
    if next.takes.is_empty() { (state.cut, state.reel, state.making, state.trouble) = (None, None, None, String::new()); return; }
    state.making = Some(cx.spawn(async move |this, cx| {
        let made = cx.background_executor().spawn(async move {
            let lengths: Vec<(PathBuf, f64)> = next.takes.iter().filter(|t| !t.still).filter_map(|t| Some((t.path.clone(), film::length(&t.path)?))).collect();
            (lengths, Cut::new(&next).map(Arc::new))
        }).await;
        let _ = this.update(cx, |room, cx| {
            let state = &mut room.parts.canvas.ui.film;
            state.lengths.extend(made.0);
            match made.1 {
                Ok(cut) => {
                    // It goes on from the moment the user was looking at.
                    let (at, on) = (state.time().min((cut.length - 0.05).max(0.0)), state.playing());
                    let shown = state.reel.take().and_then(|r| r.shown);
                    state.trouble.clear();
                    match Player::new(&cut, at) {
                        Some(player) => { if on { player.play(); } state.reel = Some(Reel { player, shown, playing: on, time: at, length: cut.length, waiting: 45 }); }
                        None => state.trouble = t!("No se pudo reproducir el montaje.").into(),
                    }
                    state.cut = Some(cut);
                    tick(room, cx);
                }
                Err(why) => state.trouble = why,
            }
            cx.notify();
        });
    }));
}
fn forget(shown: &mut Option<Arc<RenderImage>>, cx: &mut Context<Room>) { if let Some(old) = shown.take() { cx.drop_image(old, None); } }

/// Takes the picture and the time of now. Says whether it has to be looked at again.
fn advance(reel: &mut Reel, cx: &mut Context<Room>) -> bool {
    let (playing, time) = (reel.player.playing(), reel.player.time());
    let mut changed = playing != reel.playing || (playing && (time - reel.time).abs() > 0.005);
    reel.playing = playing;
    if playing { reel.time = time; }
    if let Some(next) = reel.player.frame().and_then(picture) {
        if let Some(old) = reel.shown.replace(next) { cx.drop_image(old, None); }
        (reel.waiting, changed) = (0, true);
    } else { reel.waiting = reel.waiting.saturating_sub(1); }
    if changed { cx.notify(); }
    reel.playing || reel.waiting > 0
}
/// Looks thirty times a second while something moves, and not at all when nothing does.
fn tick(room: &mut Room, cx: &mut Context<Room>) {
    if room.parts.canvas.ui.film.ticking.is_some() { return; }
    room.parts.canvas.ui.film.ticking = Some(cx.spawn(async move |this, cx| loop {
        cx.background_executor().timer(Duration::from_millis(33)).await;
        let more = this.update(cx, |room, cx| {
            let state = &mut room.parts.canvas.ui.film;
            let a = state.reel.as_mut().is_some_and(|r| advance(r, cx));
            let b = state.inline.as_mut().is_some_and(|(_, r)| advance(r, cx));
            if !a && !b { state.ticking = None; }
            a || b
        });
        if !matches!(more, Ok(true)) { return; }
    }));
}

pub fn toggle(room: &mut Room, cx: &mut Context<Room>) {
    let state = &mut room.parts.canvas.ui.film;
    let (Some(cut), Some(reel)) = (&state.cut, &mut state.reel) else { return };
    if reel.playing { reel.player.pause(); } else {
        if reel.time >= cut.length - 0.08 { reel.player.seek(0.0); reel.time = 0.0; }
        reel.player.play();
    }
    (reel.playing, reel.waiting) = (!reel.playing, 30);
    tick(room, cx);
    cx.notify();
}
/// Stops and goes to that moment.
pub fn seek(room: &mut Room, to: f64, cx: &mut Context<Room>) {
    let state = &mut room.parts.canvas.ui.film;
    let (Some(cut), Some(reel)) = (&state.cut, &mut state.reel) else { return };
    let at = to.min((cut.length - 0.02).max(0.0)).max(0.0);
    reel.player.pause();
    reel.player.seek(at);
    (reel.time, reel.playing, reel.waiting) = (at, false, 30);
    tick(room, cx);
    cx.notify();
}

/// The video of a piece, played where it is. Pressed again, it stops and goes on.
pub fn roll(room: &mut Room, piece: &str, cx: &mut Context<Room>) {
    if let Some((had, reel)) = &mut room.parts.canvas.ui.film.inline {
        if had == piece {
            if reel.playing { reel.player.pause(); } else {
                // At its end it starts over.
                if reel.time >= reel.length - 0.08 { reel.player.seek(0.0); reel.time = 0.0; }
                reel.player.play();
            }
            (reel.playing, reel.waiting) = (!reel.playing, 30);
            tick(room, cx);
            return cx.notify();
        }
    }
    if let Some((_, mut old)) = room.parts.canvas.ui.film.inline.take() { forget(&mut old.shown, cx); }
    let Some(s) = &room.parts.canvas.studio else { return };
    let Some(path) = s.board.piece(piece).and_then(|p| p.file.as_ref()).map(|f| boards::folder(&s.home, &s.board.id).join(f)) else { return };
    let (id, ratio) = (piece.to_owned(), s.board.piece(piece).map_or("16:9".into(), |p| p.ratio.clone()));
    let next = Job { takes: vec![Take { id: id.clone(), path, still: false, from: 0.0, to: None, fade: 0.0, mute: false }], ratio, music: None, loud: 0.0 };
    cx.spawn(async move |this, cx| {
        let made = cx.background_executor().spawn(async move { Cut::new(&next) }).await;
        let _ = this.update(cx, |room, cx| {
            match made.ok().and_then(|cut| Some((Player::new(&cut, 0.0)?, cut.length))) {
                Some((player, length)) => {
                    player.play();
                    if let Some((_, mut old)) = room.parts.canvas.ui.film.inline.replace((id, Reel { player, shown: None, playing: true, time: 0.0, length, waiting: 45 })) { forget(&mut old.shown, cx); }
                    tick(room, cx);
                }
                None => if let Some(s) = &mut room.parts.canvas.studio { s.notice = t!("No se pudo reproducir el vídeo").into(); },
            }
            cx.notify();
        });
    }).detach();
}
// MARK: Changes

fn film_id(room: &Room) -> Option<String> { open(room).map(|p| p.id.clone()) }
fn change(room: &mut Room, what: &str, run: impl FnOnce(&mut Piece), cx: &mut Context<Room>) {
    let Some(id) = film_id(room) else { return };
    if let Some(s) = &mut room.parts.canvas.studio { s.update(&id, Some(what), run); }
    cx.notify();
}
pub fn split(room: &mut Room, cx: &mut Context<Room>) {
    let Some(film) = open(room).cloned() else { return };
    let shots = shots(room, &film);
    let Some((i, into)) = math::here(&spans(room, &shots), room.parts.canvas.ui.film.time()) else { return };
    let (shot, path, still) = &shots[i];
    let (now, new, of, still) = (range(room, shot, path, *still), id(), shot.id.clone(), *still);
    room.parts.canvas.ui.film.picked = Some(new.clone());
    change(room, t!("Partir un clip"), move |p| { math::split(&mut p.shots, &of, into, now, still, &new); }, cx);
}
pub fn fade(room: &mut Room, shot: &str, cx: &mut Context<Room>) {
    let had = open(room).and_then(|p| p.shots.iter().find(|s| s.id == shot)).is_some_and(|s| s.fade.is_some());
    change(room, if had { t!("Quitar un fundido") } else { t!("Añadir un fundido") }, |p| if let Some(s) = p.shots.iter_mut().find(|s| s.id == shot) { s.fade = (!had).then_some(0.6) }, cx);
}
pub fn mute(room: &mut Room, shot: &str, cx: &mut Context<Room>) {
    change(room, t!("Cambiar el sonido"), |p| if let Some(s) = p.shots.iter_mut().find(|s| s.id == shot) { s.mute = !s.mute }, cx);
}
pub fn remove(room: &mut Room, shot: &str, cx: &mut Context<Room>) {
    let Some(film) = film_id(room) else { return };
    if let Some(s) = &mut room.parts.canvas.studio {
        s.edit(t!("Quitar un clip"), |b| {
            let Some(p) = b.piece_mut(&film) else { return };
            let Some(of) = p.shots.iter().find(|s| s.id == shot).map(|s| s.piece.clone()) else { return };
            p.shots.retain(|s| s.id != shot);
            let last = !p.shots.iter().any(|s| s.piece == of);
            if let Some(first) = p.shots.first_mut() { first.fade = None; }
            // Its last part goes out: it is no longer connected.
            if last { b.links.retain(|w| !(w.from == of && w.to == film)); }
        });
    }
    room.parts.canvas.ui.film.picked = None;
    cx.notify();
}
pub fn key(room: &mut Room, key: &str, cx: &mut Context<Room>) -> bool {
    match key {
        "space" => toggle(room, cx),
        "left" | "right" => { let at = room.parts.canvas.ui.film.time() + if key == "left" { -1.0 } else { 1.0 } / 30.0; seek(room, at, cx) }
        "backspace" | "delete" => { let Some(shot) = room.parts.canvas.ui.film.picked.clone() else { return true }; remove(room, &shot, cx) }
        "s" => split(room, cx),
        _ => return false,
    }
    true
}

// MARK: The hand

pub fn dragged(room: &mut Room, at: Point<Pixels>, each: f64, cx: &mut Context<Room>) {
    let x = f32::from(at.x);
    let state = &mut room.parts.canvas.ui.film;
    match &mut state.drag {
        Some(Drag::Scrub) => { let to = f64::from(x - state.zero) / each; seek(room, to, cx) }
        Some(Drag::Loud) => {
            let now = f64::from((x - f32::from(state.volume.origin.x)) / f32::from(state.volume.size.width).max(1.0)).clamp(0.0, 1.0);
            let Some(id) = film_id(room) else { return };
            if let Some(s) = &mut room.parts.canvas.studio { s.update(&id, None, |p| p.loud = Some(now)); }
            cx.notify();
        }
        Some(Drag::Move { x: from, by, moved, .. }) => { *by = x - *from; *moved |= by.abs() >= 5.0; cx.notify(); }
        Some(Drag::Trim { id, first, x: from, old, now }) => {
            let (id, first, old, moved) = (id.clone(), *first, *old, f64::from(x - *from) / each);
            let mut next = *now;
            if let Some(film) = open(room) {
                if let Some((shot, path, still)) = shots(room, film).iter().find(|s| s.0.id == id) { next = math::trim(old, moved, whole(room, shot, path, *still), first); }
            }
            if let Some(Drag::Trim { now, .. }) = &mut room.parts.canvas.ui.film.drag { *now = next; }
            cx.notify();
        }
        None => {}
    }
}
pub fn dropped(room: &mut Room, each: f64, cx: &mut Context<Room>) {
    let Some(film) = open(room).cloned() else { return };
    let shots = shots(room, &film);
    // Measured before letting go: what is being trimmed counts.
    let spans = spans(room, &shots);
    match room.parts.canvas.ui.film.drag.take() {
        Some(Drag::Move { id, by, moved: true, .. }) => {
            let spot = math::spot(&spans, &id, f64::from(by) / each);
            if shots.iter().position(|s| s.0.id == id) != Some(spot) {
                let seen: Vec<String> = shots.iter().map(|s| s.0.id.clone()).collect();
                change(room, t!("Ordenar los clips"), |p| math::move_to(&mut p.shots, &id, spot, &seen), cx);
            }
        }
        Some(Drag::Trim { id, old, now, .. }) if old != now => {
            let Some((shot, path, still)) = shots.iter().find(|s| s.0.id == id) else { return };
            let full = !*still && now.1 >= whole(room, shot, path, *still) - 0.02;
            change(room, t!("Recortar un clip"), |p| if let Some(s) = p.shots.iter_mut().find(|s| s.id == id) { s.from = now.0; s.to = (!full).then_some(now.1); }, cx);
        }
        _ => {}
    }
    cx.notify();
}

// MARK: The pictures of each clip

fn strips(room: &mut Room, film: &Piece, cx: &mut Context<Room>) {
    let shots = shots(room, film);
    let spans = spans(room, &shots);
    let wide = f64::from(f32::from(room.parts.canvas.ui.bounds.size.width));
    let each = math::each(wide, math::length(&spans));
    for ((shot, path, still), span) in shots.iter().zip(&spans) {
        let r = range(room, shot, path, *still);
        let count = if *still { 1 } else { ((span.length * each / 96.0).ceil() as usize).clamp(1, 12) };
        // As wide as `line::clip` draws each one, which is 72 high.
        let shape = ((span.length * each - 2.0).max(18.0) / count as f64 / 72.0).max(0.1);
        let of = (path.clone(), (r.0 * 4.0) as i64, if *still { (shape * 72.0) as i64 } else { (r.1 * 4.0) as i64 }, count);
        let had = room.parts.canvas.ui.film.strips.get(&shot.id);
        if had.is_some_and(|s| s.of == of) { continue; }
        let pictures = had.map_or(vec![], |s| s.pictures.clone());
        // Trimming asks for them many times: only the last one counts.
        let wait = !pictures.is_empty();
        let (id, path, still) = (shot.id.clone(), path.clone(), *still);
        let making = cx.spawn({ let id = id.clone(); async move |this, cx| {
            if wait { cx.background_executor().timer(Duration::from_millis(160)).await; }
            let made = cx.background_executor().spawn(async move {
                let times: Vec<f64> = (0..count).map(|i| r.0 + (r.1 - r.0) * (i as f64 + 0.5) / count as f64).collect();
                film::frames(&path, still, &times).into_iter().filter_map(|f| cropped(f, shape)).collect::<Vec<_>>()
            }).await;
            let _ = this.update(cx, |room, cx| {
                if let Some(strip) = room.parts.canvas.ui.film.strips.get_mut(&id).filter(|_| !made.is_empty()) { for old in std::mem::replace(&mut strip.pictures, made) { cx.drop_image(old, None); } }
                cx.notify();
            });
        } });
        room.parts.canvas.ui.film.strips.insert(id, Strip { of, pictures, _making: making });
    }
}
pub fn strip(room: &Room, shot: &str) -> Vec<Arc<RenderImage>> { room.parts.canvas.ui.film.strips.get(shot).map_or(vec![], |s| s.pictures.clone()) }

// MARK: Music and export

const SOUNDS: [&str; 8] = ["mp3", "m4a", "wav", "aac", "aif", "aiff", "flac", "caf"];
pub fn choose_song(_: &mut Room, cx: &mut Context<Room>) {
    let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: Some(t!("Añadir").into()) });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = chosen.await else { return };
        let Some(path) = paths.into_iter().next() else { return };
        let _ = this.update(cx, |room, cx| score(room, path, cx));
    }).detach();
}
/// The music of the film, kept with the canvas.
pub fn score(room: &mut Room, path: PathBuf, cx: &mut Context<Room>) {
    let Some(film) = film_id(room) else { return };
    let Some(s) = &mut room.parts.canvas.studio else { return };
    let name = path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    if !path.extension().is_some_and(|e| SOUNDS.iter().any(|s| e.eq_ignore_ascii_case(s))) { s.notice = tf!("{name} no es una canción", name = name); return cx.notify(); }
    let (home, board) = (s.home.clone(), s.board.id.clone());
    let song = path.file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or(name);
    cx.spawn(async move |this, cx| {
        let kept = cx.background_executor().spawn({ let board = board.clone(); async move { boards::keep(&home, &board, &path) } }).await;
        super::desks::within(&this, cx, &board, |room, cx| {
            let Some(s) = &mut room.parts.canvas.studio else { return };
            match kept { Ok(file) => s.update(&film, Some(t!("Añadir música")), |p| { p.music = Some(file); p.song = Some(song); }), Err(why) => s.notice = why }
            cx.notify();
        });
    }).detach();
}
pub fn drop_song(room: &mut Room, cx: &mut Context<Room>) { change(room, t!("Quitar la música"), |p| { p.music = None; p.song = None; }, cx) }
pub fn save(room: &mut Room, cx: &mut Context<Room>) {
    let Some(film) = open(room) else { return };
    let name = format!("{}.mp4", film.name.replace(['/', '\\', ':'], "-"));
    let chosen = cx.prompt_for_new_path(&bruh_core::process::home().join("Downloads"), Some(&name));
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(path))) = chosen.await else { return };
        let _ = this.update(cx, |room, cx| export(room, path, cx));
    }).detach();
}
pub fn export(room: &mut Room, path: PathBuf, cx: &mut Context<Room>) {
    // Cut again from what there is now: the one of the preview may still be a change behind.
    let Some(next) = open(room).map(|film| job(room, film)) else { return };
    let state = &mut room.parts.canvas.ui.film;
    if state.cut.is_none() || state.saving.is_some() { return; }
    state.trouble.clear();
    if let Some(reel) = &mut state.reel { reel.player.pause(); reel.playing = false; }
    let (stop, done) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU32::new(0)));
    let (halt, told, to) = (stop.clone(), done.clone(), path.clone());
    let work = cx.background_executor().spawn(async move { Cut::new(&next)?.export(&to, &halt, &mut |p| told.store((p * 1000.0) as u32, Ordering::Relaxed)) });
    let task = cx.spawn(async move |this, cx| {
        let mut work = std::pin::pin!(work);
        let ended = loop {
            let wait = cx.background_executor().timer(Duration::from_millis(200));
            match futures::future::select(work, wait).await {
                futures::future::Either::Left((ended, _)) => break ended,
                futures::future::Either::Right((_, again)) => { work = again; if this.update(cx, |_, cx| cx.notify()).is_err() { return; } }
            }
        };
        let _ = this.update(cx, |room, cx| {
            room.parts.canvas.ui.film.saving = None;
            match ended {
                Ok(()) => { room.body.chimes.play(Chime::Made); cx.reveal_path(&path); }
                // Said over the preview: an open piece covers the notices of the board.
                Err(why) => room.parts.canvas.ui.film.trouble = why,
            }
            cx.notify();
        });
    });
    state.saving = Some((stop, done, task));
    cx.notify();
}
pub fn cancel(room: &mut Room, cx: &mut Context<Room>) { room.parts.canvas.ui.film.cancel(); cx.notify(); }
