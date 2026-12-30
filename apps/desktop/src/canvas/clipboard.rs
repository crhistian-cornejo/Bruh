//! Copying and pasting pieces, on the same canvas or in another. The clipboard of the system gets their words, which also says
//! whether what it holds is still what was copied here: something copied since, elsewhere, wins.
use super::*;
use crate::room::Room;
use bruh_core::board::{Piece, Wire, arrange, store};

pub struct Clip { board: String, pieces: Vec<Piece>, wires: Vec<Wire>, words: String, /** How many times it has been pasted, so one does not cover the last. */ times: u32 }

pub fn copy(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let Some(s) = &room.parts.canvas.studio else { return false };
    let ids = s.chosen();
    let pieces: Vec<Piece> = s.board.pieces.iter().filter(|p| ids.contains(&p.id)).cloned().collect();
    if pieces.is_empty() { return false; }
    let words = pieces.iter().map(|p| if p.kind == bruh_core::board::Kind::Text && !p.prompt.is_empty() { p.prompt.clone() } else { p.name.clone() }).collect::<Vec<_>>().join("\n");
    let wires = s.board.links.iter().filter(|w| ids.contains(&w.to)).cloned().collect();
    let board = s.board.id.clone();
    cx.write_to_clipboard(ClipboardItem::new_string(words.clone()));
    room.parts.canvas.ui.clip = Some(Clip { board, pieces, wires, words, times: 0 });
    true
}

/// `false` when what is in the clipboard did not come from here.
pub fn paste(room: &mut Room, cx: &mut Context<Room>) -> bool {
    let said = cx.read_from_clipboard().and_then(|i| i.text());
    let size = room.parts.canvas.ui.bounds.size;
    let view = room.parts.canvas.ui.camera.goal();
    let Some(clip) = room.parts.canvas.ui.clip.as_mut().filter(|c| said.as_ref() == Some(&c.words)) else { return false };
    let Some(s) = &mut room.parts.canvas.studio else { return false };
    let boxes: Vec<arrange::Rect> = clip.pieces.iter().map(|p| (p.x, p.y, p.w, p.h)).collect();
    let Some(group) = arrange::bounds(&boxes) else { return false };
    let seen = arrange::between(view.world(0.0, 0.0), view.world(f32::from(size.width), f32::from(size.height)));
    clip.times += 1;
    let delta = arrange::paste_shift(group, seen, 32.0 * clip.times as f64);
    let (mut pieces, wires, from, what) = (clip.pieces.clone(), clip.wires.clone(), clip.board.clone(), t!("Pegar"));
    if from == s.board.id { s.graft(what, pieces, wires, delta, ""); return true; }
    // Its pictures live in the folder of its canvas: they come along before the pieces are put down.
    let (home, to) = (s.home.clone(), s.board.id.clone());
    cx.spawn(async move |this, cx| {
        let target = to.clone();
        let pieces = cx.background_executor().spawn(async move {
            let (a, b) = (store::folder(&home, &from), store::folder(&home, &to));
            let _ = std::fs::create_dir_all(&b);
            let (old, new) = (store::address("", &from), store::address("", &to));
            for p in &mut pieces {
                let mut names: Vec<String> = [&p.file, &p.poster, &p.music].into_iter().flatten().cloned().collect();
                names.extend(p.html.split(&old).skip(1).map(|rest| rest.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-').collect()));
                for name in names.iter().filter(|n| !n.is_empty() && !n.contains(['/', '\\'])) { let _ = std::fs::copy(a.join(name), b.join(name)); }
                p.html = p.html.replace(&old, &new);
            }
            pieces
        }).await;
        super::desks::within(&this, cx, &target, |room, cx| {
            if let Some(s) = room.parts.canvas.studio.as_mut().filter(|s| s.board.id == target) { s.graft(what, pieces, wires, delta, ""); }
            cx.notify();
        });
    }).detach();
    true
}
