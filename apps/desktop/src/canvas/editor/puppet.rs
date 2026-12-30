//! The orders of the script for the film: a made up canvas with clips made by hand, and what the hand would do.
use super::*;
use bruh_core::board::{Board, Wire};
use std::path::Path;

/// `dir` has `a.mp4`, `b.mp4` and `pic.png`, made with ffmpeg.
fn sample(room: &mut Room, dir: &Path, empty: bool, cx: &mut Context<Room>) {
    room.open_canvas(cx);
    let project = crate::canvas::project(room);
    let home = crate::canvas::studio(room, cx).home.clone();
    let id = crate::canvas::studio(room, cx).board.id.clone();
    let mut board = Board { id, name: "Montaje de prueba".into(), project, ..Board::default() };
    let mut film = Piece::new(Kind::Film, "Montaje", 800.0, 0.0, 480.0, 270.0);
    film.ratio = "16:9".into();
    let clips = if empty { vec![] } else { vec![("a.mp4", "Amanecer", Kind::Video), ("b.mp4", "Un paseo largo por el puerto de noche", Kind::Video), ("pic.png", "Cartel", Kind::Image)] };
    for (i, (file, name, kind)) in clips.into_iter().enumerate() {
        let mut piece = Piece::new(kind, name, 0.0, i as f64 * 320.0, 480.0, 270.0);
        piece.ratio = "16:9".into();
        let Ok(kept) = boards::keep(&home, &board.id, &dir.join(file)) else { return eprintln!("film: falta {file}") };
        if kind == Kind::Video {
            piece.seconds = film::length(&dir.join(file)).unwrap_or(4.0).round() as u32;
            if let Some(f) = film::frames(&dir.join(file), false, &[0.6]).pop() {
                let mut bgra = f.bgra;
                for p in bgra.chunks_mut(4) { p.swap(0, 2); }
                let poster = format!("cartel{i}.png");
                if image::RgbaImage::from_raw(f.width, f.height, bgra).is_some_and(|img| img.save(boards::folder(&home, &board.id).join(&poster)).is_ok()) { piece.poster = Some(poster); }
            }
        }
        piece.file = Some(kept);
        board.links.push(Wire::of(&piece.id, &film.id));
        board.pieces.push(piece);
    }
    board.pieces.push(film);
    board.splice();
    let s = crate::canvas::studio(room, cx);
    s.ready = true;
    s.pose(board);
    s.dirty = true;
    s.aim = Some(crate::canvas::studio::Aim::Fit(true));
}

pub fn order(room: &mut Room, more: &str, cx: &mut Context<Room>) {
    let (what, rest) = more.split_once(' ').unwrap_or((more, ""));
    let nth = |room: &Room, n: &str| open(room).and_then(|p| p.shots.get(n.parse::<usize>().ok()?).map(|s| s.id.clone()));
    let numbers: Vec<f64> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
    match what {
        "sample" => sample(room, Path::new(rest), false, cx),
        "empty" => sample(room, Path::new(rest), true, cx),
        "open" => { let s = crate::canvas::studio(room, cx); let id = s.board.pieces.iter().find(|p| p.kind == Kind::Film).map(|p| p.id.clone()); if let Some(id) = id { s.enter(&id); if s.open.is_none() { s.open = Some(crate::canvas::studio::Opened { piece: id, code: false }); } } }
        "play" => toggle(room, cx),
        "seek" => seek(room, numbers.first().copied().unwrap_or(0.0), cx),
        "pick" => room.parts.canvas.ui.film.picked = nth(room, rest),
        "split" => split(room, cx),
        "fade" => { if let Some(id) = nth(room, rest) { fade(room, &id, cx); } }
        "mute" => { if let Some(id) = nth(room, rest) { mute(room, &id, cx); } }
        "remove" => { if let Some(id) = nth(room, rest) { remove(room, &id, cx); } }
        // `trim n end seconds` and `move n seconds`, through the same code as the hand.
        "trim" | "move" => {
            let (n, rest) = rest.split_once(' ').unwrap_or((rest, ""));
            let (Some(id), Some(film)) = (nth(room, n), open(room).cloned()) else { return };
            let all = shots(room, &film);
            let each = 100.0;
            room.parts.canvas.ui.film.drag = if what == "move" { Some(Drag::Move { id, x: 0.0, by: 0.0, moved: false }) } else {
                let Some((shot, path, still)) = all.iter().find(|s| s.0.id == id) else { return };
                let old = range(room, shot, path, *still);
                Some(Drag::Trim { id, first: rest.starts_with("in"), x: 0.0, old, now: old })
            };
            let by: f64 = rest.rsplit(' ').next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
            dragged(room, point(px((by * each) as f32), px(0.0)), each, cx);
            if !rest.ends_with("hold") { dropped(room, each, cx); }
        }
        "song" => score(room, rest.into(), cx),
        "export" => export(room, rest.into(), cx),
        "cancel" => cancel(room, cx),
        "trouble" => room.parts.canvas.ui.film.trouble = rest.into(),
        "roll" => { let id = crate::canvas::studio(room, cx).board.pieces.get(numbers.first().copied().unwrap_or(0.0) as usize).map(|p| p.id.clone()); if let Some(id) = id { roll(room, &id, cx); } }
        "undo" => { crate::canvas::studio(room, cx).undo(); }
        "state" => {
            let state = &room.parts.canvas.ui.film;
            let shots = open(room).map(|p| p.shots.iter().map(|s| (s.from, s.to, s.fade, s.mute)).collect::<Vec<_>>());
            if let Some((_, r)) = &state.inline { eprintln!("film: en el lienzo t={:.2} playing={} shown={}", r.time, r.playing, r.shown.is_some()); }
            eprintln!("film: t={:.2} playing={} length={:?} ticking={} exporting={:?} shown={} trouble={:?} song={:?} shots={shots:?}", state.time(), state.playing(), state.cut.as_ref().map(|c| c.length),
                state.ticking.is_some(), state.exporting(), state.reel.as_ref().is_some_and(|r| r.shown.is_some()), state.trouble, open(room).and_then(|p| p.song.clone()));
        }
        _ => eprintln!("film: no such order: {what}"),
    }
}
