//! The versions of a whole canvas: what was on it at the end of each turn, to go back to it. Each body has a file of its own beside
//! the canvas, so that keeping forty costs nothing to who only opens it.
use super::{Board, Piece, store};
use crate::{Done, model::now, store as files};
use serde::{Deserialize, Serialize};
use std::{hash::{DefaultHasher, Hash, Hasher}, path::{Path, PathBuf}};

/// How many are kept.
const MOST: usize = 40;

/// One of them, as the list of the canvas has it.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct Mark { pub n: u32, pub said: String, pub date: f64, /// Of what was on it, to know whether anything changed since.
    pub digest: String }

fn file(home: &Path, id: &str, n: u32) -> PathBuf { store::folder(home, id).join("versiones").join(format!("{n}.json")) }
/// What a version holds: the pieces as they are, without the versions of each, and how they join.
fn body(board: &Board) -> Board {
    let pieces = board.pieces.iter().map(|p| Piece { versions: vec![], now: None, swift: None, ..p.clone() }).collect();
    Board { pieces, marks: vec![], mark: None, updated: 0.0, ..board.clone() }
}
fn digest(body: &Board) -> String {
    let mut h = DefaultHasher::new();
    serde_json::to_vec(body).unwrap_or_default().hash(&mut h);
    format!("{:016x}", h.finish())
}

/// Keeps what there is now as a new version. Nothing when it is what the version in front already has, or there is nothing.
pub fn cut(home: &Path, board: &Board, said: &str) -> Done<Option<Mark>> {
    let body = body(board);
    let digest = digest(&body);
    if board.pieces.is_empty() && board.marks.is_empty() || board.marks.iter().any(|m| Some(m.n) == board.mark && m.digest == digest) { return Ok(None); }
    let n = board.marks.last().map_or(0, |m| m.n) + 1;
    files::keep(&file(home, &board.id, n), &body)?;
    Ok(Some(Mark { n, said: said.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect(), date: now(), digest }))
}
/// Puts it in the list, and lets go of the oldest ones.
pub fn add(home: &Path, board: &mut Board, mark: Mark) {
    if board.marks.iter().any(|m| m.n >= mark.n) { return; }
    board.mark = Some(mark.n);
    board.marks.push(mark);
    while board.marks.len() > MOST { let old = board.marks.remove(0); let _ = std::fs::remove_file(file(home, &board.id, old.n)); }
}
/// The canvas as it was in that version. Its name and its project stay as they are now, and each piece keeps its own versions.
pub fn back(home: &Path, board: &Board, n: u32) -> Option<Board> {
    let old: Board = files::load(&file(home, &board.id, n))?;
    let pieces = old.pieces.into_iter().map(|was| {
        let Some(now) = board.piece(&was.id) else { return was };
        if (&now.html, &now.file, &now.detail) == (&was.html, &was.file, &was.detail) { return Piece { versions: now.versions.clone(), now: now.now, swift: now.swift.clone(), ..was }; }
        // What it has now is not lost: it stays as the version before of that piece.
        let mut next = now.clone();
        next.renew(&tf!("Lienzo v{n}", n = n), |p| *p = Piece { versions: std::mem::take(&mut p.versions), now: p.now, ..was.clone() });
        next
    }).collect();
    Some(Board { pieces, links: old.links, hops: old.hops, mark: Some(n), ..board.clone() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Kind;
    #[test]
    fn a_canvas_goes_back_to_what_it_was_and_forgets_the_oldest() {
        let home = std::env::temp_dir().join(format!("bruh-marks-{}", crate::model::id()));
        let mut b = Board::default();
        assert_eq!(cut(&home, &b, "nada").unwrap(), None);
        let mut p = Piece::new(Kind::Page, "A", 0.0, 0.0, 100.0, 100.0);
        p.html = "one".into();
        b.pieces.push(p);
        let m = cut(&home, &b, " Una  web ").unwrap().unwrap();
        assert_eq!((m.n, m.said.as_str()), (1, "Una web"));
        add(&home, &mut b, m);
        // The same again is not another version, and when it was saved does not count.
        b.updated += 5.0;
        assert_eq!(cut(&home, &b, "x").unwrap(), None);
        let id = b.pieces[0].id.clone();
        b.piece_mut(&id).unwrap().renew("dos", |p| p.html = "two".into());
        b.pieces.push(Piece::new(Kind::Image, "B", 200.0, 0.0, 50.0, 50.0));
        let m = cut(&home, &b, "dos").unwrap().unwrap();
        add(&home, &mut b, m);
        let old = back(&home, &b, 1).unwrap();
        assert_eq!((old.pieces.len(), old.pieces[0].html.as_str(), old.mark, old.marks.len()), (1, "one", Some(1), 2));
        assert!(old.pieces[0].versions.iter().any(|v| v.html == "two"));
        // Going back is not a change, and what is done after it is.
        assert_eq!(cut(&home, &old, "x").unwrap(), None);
        for i in 0..45 { b.pieces[0].html = i.to_string(); let m = cut(&home, &b, "x").unwrap().unwrap(); add(&home, &mut b, m); }
        assert_eq!((b.marks.len(), b.marks[0].n), (MOST, 8));
        assert!(back(&home, &b, 1).is_none() && back(&home, &b, 8).is_some());
        std::fs::remove_dir_all(home).unwrap();
    }
}
