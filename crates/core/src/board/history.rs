//! What can be undone on the canvas: the whole board before each change, with the name of the change.
use super::Board;
use crate::model::now;

#[derive(Clone)]
pub struct Moment { pub what: String, pub board: Board, pub date: f64 }
#[derive(Default)]
pub struct History { pub past: Vec<Moment>, pub future: Vec<Moment> }
impl History {
    /// Keeps how it was before a change. Says nothing when the change left it the same.
    pub fn note(&mut self, what: &str, before: Board, after: &Board) {
        if &before == after { return; }
        self.past.push(Moment { what: what.into(), board: before, date: now() });
        if self.past.len() > 60 { self.past.remove(0); }
        self.future.clear();
    }
    pub fn undo(&mut self, board: &mut Board) -> Option<String> {
        let last = self.past.pop()?;
        self.future.push(Moment { what: last.what.clone(), board: std::mem::replace(board, last.board), date: now() });
        Some(last.what)
    }
    pub fn redo(&mut self, board: &mut Board) -> Option<String> {
        let next = self.future.pop()?;
        self.past.push(Moment { what: next.what.clone(), board: std::mem::replace(board, next.board), date: now() });
        Some(next.what)
    }
    /// Goes back to before the change at `i`, keeping the rest to redo.
    pub fn back(&mut self, i: usize, board: &mut Board) { while self.past.len() > i { if self.undo(board).is_none() { break; } } }
    pub fn clear(&mut self) { self.past.clear(); self.future.clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn undo_and_redo_walk_the_changes() {
        let (mut h, mut b) = (History::default(), Board::default());
        h.note("Nada", b.clone(), &b);
        assert!(h.past.is_empty());
        for name in ["a", "b", "c"] { let before = b.clone(); b.name = name.into(); h.note(name, before, &b); }
        assert_eq!((h.undo(&mut b).as_deref(), b.name.as_str()), (Some("c"), "b"));
        assert_eq!((h.redo(&mut b).as_deref(), b.name.as_str()), (Some("c"), "c"));
        h.back(1, &mut b);
        assert_eq!((b.name.as_str(), h.past.len(), h.future.len()), ("a", 1, 2));
    }
}
