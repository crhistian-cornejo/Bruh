//! Small letters woven into two corners of a plain background, as the cloth of the notch: tight against the edges and gone before
//! what is read. They drift as slowly as a cloth in still air; who draws them stops the clock when there is nobody to see it.
//! Among them, words and numbers of the trade come out of the signs, stay a while and go back to being cloth.
use super::dither::bayer;
use gpui::*;

/// From the emptiest to the fullest. None is as dense as those of the notch: here they are only a grain.
const LETTERS: &str = ".:-=+*x%#";
const SIZE: f32 = 8.0;
/// A little tighter than the letters ask for: close together and faint they read as a tone, and apart as dirt behind the words.
const CELL: (f32, f32) = (5.2, 8.0);
/// How much fuller than its threshold a cell has to be for its letter to be whole. Below that it is melting, so that none pops in
/// or out as the cloth moves.
const MELT: f32 = 0.46;

/// What is read in the cloth, short enough to fit where it is full.
const WORDS: &[&str] = &["git", "push", "bruh", "unwrap", "404", "commit", "0x1f", "merge", "async", "200", "rust", "diff", "1010", "await", "cargo",
    "rebase", "127.0.0.1", "fork", "json", "3000", "main", "deploy", "ssh", "0.0.1", "stash", "wgsl", "mut", "8080", "pull", "sudo", "npm", "api"];
/// The signs of all those words, in an order in which the letters of code join none of them.
const SIGNS: &str = "0123456789abcdefghijklmnopqrstuvwxyz.";
/// In how many threads there can be a word at once: every so many rows it is the same one, so that two never meet.
const LANES: usize = 8;
/// How long a word takes to come, stay and go, in seconds, and how long each of its letters is a sign that turns before and after.
const STAY: f32 = 11.0;
const TURNING: f32 = 0.6;
/// How much more ink a word has than the cloth around it: to be found by who looks, not to call anybody.
const READ: f32 = 1.5;

fn smooth(v: f32) -> f32 { let t = v.clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// How far a corner reaches along each side of a ground this big. It never gets to the middle, where a chat is.
fn reach(width: f32, height: f32) -> (f32, f32) { ((width * 0.42).min(460.0), (height * 0.46).min(380.0)) }

/// How full a cell is before the folds: what does not move.
fn slope(x: f32, y: f32, (wide, tall): (f32, f32)) -> f32 {
    if x >= wide || y >= tall { return 0.0; }
    smooth(1.0 - ((x / wide).powf(0.56) + (y / tall).powf(0.56)).powf(1.0 / 0.56))
}
/// How full a cell is, from 0 to 1, `x` and `y` points from its corner, at the moment `t` in seconds. The curve is hollow: it runs
/// far along both sides and leaves the inside free. Only the folds move, never how far it reaches.
pub fn fullness(x: f32, y: f32, far: (f32, f32), t: f32) -> f32 {
    let slope = slope(x, y, far);
    if slope <= 0.0 { return 0.0; }
    // Two folds that cross at paces that do not match: it never looks like a loop.
    let wave = 0.6 * (x * 0.021 + y * 0.034 - t * 0.42).sin() + 0.4 * (x * 0.013 - y * 0.041 + t * 0.29).sin();
    (slope * 0.92 + wave * 0.24 * slope.sqrt()).clamp(0.0, 1.0)
}
/// How much there is of the letter of a cell this full, from 0 to 1.
fn shown(full: f32, threshold: f32) -> f32 { smooth((full - threshold * 0.36 - 0.01) / MELT) * (0.3 + 0.7 * full) }

/// A number from 0 to 1 that is always the same for these three.
fn chance(a: usize, b: usize, c: usize) -> f32 {
    let mut n = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77) ^ (c as u32).wrapping_mul(0xc2b2_ae3d);
    n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ (n >> 12)).wrapping_mul(0x297a_2d39);
    (n ^ (n >> 15)) as f32 / u32::MAX as f32
}
fn middle(column: usize, row: usize) -> (f32, f32) { ((column as f32 + 0.5) * CELL.0, (row as f32 + 0.5) * CELL.1) }

/// A word in the cloth: its row, its nearest column to the side, and how long it has been there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Woven { word: &'static str, row: usize, column: usize, age: f32 }
/// The word of a lane of a corner at the moment `t`. It keeps its place from the moment it comes until it goes.
fn woven(corner: usize, lane: usize, far: (f32, f32), t: f32) -> Option<Woven> {
    let own = corner * LANES + lane;
    // Each lane at its own moment: they come one after another and never all together.
    let turn = t / STAY + chance(own, 1, 7) + 1.0;
    let (round, age) = (turn as usize, turn.fract() * STAY);
    let (rows, columns) = ((far.1 / CELL.1) as usize / LANES, (far.0 / CELL.0) as usize);
    // Some of the places it is given are too thin to read a word in.
    (0..12).find_map(|n| {
        let pick = |what: usize, of: usize| (chance(own, round, n * 4 + what) * of as f32) as usize;
        // The lanes share out the words, so that the same one is never twice in a corner.
        let word = WORDS[(pick(0, WORDS.len() / LANES) * LANES + lane).min(WORDS.len() - 1)];
        // The first rows are the longest and hold the most.
        let (row, column) = (lane + LANES * pick(1, rows.clamp(1, 4)), pick(2, columns / 2));
        let (x, y) = middle(column + word.len(), row);
        (slope(x, y, far) > 0.16).then_some(Woven { word, row, column, age })
    })
}
/// What a letter of a word is at that age.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Thread { Cloth, Turning, Read }
fn thread(age: f32, letter: usize) -> Thread {
    let late = letter as f32 * 0.09;
    let (come, gone) = (age - late, age - late - (STAY - 2.4));
    if come < 0.0 || gone > TURNING { Thread::Cloth } else if come < TURNING || gone > 0.0 { Thread::Turning } else { Thread::Read }
}

/// Weaves both corners over `bounds` in one ink, at the moment `t`. `strength` is what the fullest letter gets of it.
pub fn paint(bounds: Bounds<Pixels>, ink: Hsla, strength: f32, t: f32, window: &mut Window) {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let far = reach(width, height);
    if strength <= 0.0 || far.0 < CELL.0 * 4.0 { return; }
    let shape = |signs: &'static str| -> Vec<(FontId, GlyphId)> {
        let run = TextRun { len: signs.len(), font: font(crate::cards::code::mono()), color: ink, background_color: None, underline: None, strikethrough: None };
        let line = window.text_system().shape_line(signs.into(), px(SIZE), &[run], None);
        line.runs.iter().flat_map(|r| r.glyphs.iter().map(|g| (r.font_id, g.id))).collect()
    };
    let (letters, signs) = (shape(LETTERS), shape(SIGNS));
    if letters.is_empty() { return; }
    // Without a sign for each one a word would say something else.
    let reads = signs.len() == SIGNS.len();
    let words: [[Option<Woven>; LANES]; 2] = std::array::from_fn(|corner| std::array::from_fn(|lane| woven(corner, lane, far, t).filter(|_| reads)));
    for row in 0..(far.1 / CELL.1) as usize { for column in 0..(far.0 / CELL.0) as usize {
        let (x, y) = middle(column, row);
        let full = fullness(x, y, far, t);
        if full <= 0.0 { continue; }
        let much = shown(full, bayer(column, row));
        let own = letters[((full * letters.len() as f32) as usize).min(letters.len() - 1)];
        // Above on the right, and the same turned half round below on the left.
        let above = point(px(width - x - CELL.0 / 2.0), px(y + CELL.1 * 0.3));
        let below = point(px(x - CELL.0 / 2.0), px(height - y + CELL.1 * 0.3));
        for (corner, at) in [above, below].into_iter().enumerate() {
            let (mut glyph, mut much) = (own, much);
            if let Some(w) = words[corner][row % LANES].filter(|w| w.row == row && (w.column..w.column + w.word.len()).contains(&column)) {
                // Both are read from left to right, and above the columns are counted from the right.
                let letter = if corner == 0 { w.word.len() - 1 - (column - w.column) } else { column - w.column };
                let read = READ * (0.26 + 0.74 * slope(x, y, far));
                match thread(w.age, letter) {
                    Thread::Cloth => {}
                    Thread::Turning => {
                        let luck = chance(row, column, corner);
                        glyph = signs[(chance(row, column, (t * 7.0 + luck) as usize) * signs.len() as f32) as usize % signs.len()];
                        much = (much + read) / 2.0;
                    }
                    Thread::Read => if let Some(sign) = SIGNS.find(w.word.as_bytes()[letter] as char) { (glyph, much) = (signs[sign], read); }
                }
            }
            // Fainter than this it is not seen, and there are many of them.
            if strength * much < 0.006 { continue; }
            let _ = window.paint_glyph(bounds.origin + at, glyph.0, glyph.1, px(SIZE), ink.opacity(strength * much));
        }
    } }
}

#[cfg(test)]
mod tests {
    use super::{CELL, LANES, SIGNS, STAY, Thread, WORDS, fullness, reach, shown, thread, woven};
    #[test]
    fn it_hugs_the_corner_and_leaves_the_middle_free() {
        for (w, h) in [(360.0, 460.0), (964.0, 640.0), (2560.0, 1400.0)] { for t in 0..200 {
            let (far, t) = (reach(w, h), t as f32 * 0.7);
            assert!(fullness(2.0, 2.0, far, t) > 0.6);
            // The two corners never meet, and nothing gets to the middle.
            assert!(far.0 * 2.0 < w && far.1 * 2.0 < h);
            assert_eq!(fullness(w / 2.0, h / 2.0, far, t), 0.0);
            // Hollow: along a side it goes on where, inside, there is none left.
            assert!(fullness(far.0 * 0.35, 4.0, far, t) > 0.0 && fullness(far.0 * 0.35, far.1 * 0.35, far, t) == 0.0);
        } }
    }
    /// From one drawing to the next no letter jumps: it is a drift and not a flicker.
    #[test]
    fn it_moves_without_a_jump() {
        let far = reach(1180.0, 780.0);
        let mut moved = 0.0f32;
        for n in 0..600 { for (x, y) in [(20.0, 8.0), (90.0, 12.0), (12.0, 120.0), (60.0, 40.0)] { for threshold in [0.1, 0.5, 0.9] {
            let at = |n: i32| shown(fullness(x, y, far, n as f32 / 12.0), threshold);
            let step = (at(n + 1) - at(n)).abs();
            assert!(step < 0.05, "{step} at {n}");
            moved = moved.max((at(n) - at(0)).abs());
        } } }
        assert!(moved > 0.15, "{moved}");
    }
    #[test]
    fn words_come_stay_in_their_place_and_go() {
        assert!(WORDS.iter().all(|w| w.chars().all(|c| SIGNS.contains(c))));
        for w in WORDS { for letter in 0..w.len() {
            // It comes out of the cloth and goes back to it, and there is time to read it.
            assert_eq!((thread(0.0, letter + 1), thread(STAY, letter)), (Thread::Cloth, Thread::Cloth), "{w}");
            assert!((20..80).all(|a| thread(a as f32 / 10.0, letter) == Thread::Read), "{w}");
        } }
        for (w, h) in [(360.0, 460.0), (1180.0, 780.0), (2560.0, 1400.0)] {
            let far = reach(w, h);
            let (mut seen, mut most) = (std::collections::HashSet::new(), 0);
            for corner in 0..2 { let mut last = [None; LANES]; for step in 0..4000 {
                let t = step as f32 * 0.1;
                let all: Vec<_> = (0..LANES).filter_map(|lane| woven(corner, lane, far, t)).collect();
                most = most.max(all.len());
                // Two of them never on the same row, and none out of the cloth.
                assert!(all.iter().enumerate().all(|(i, a)| all[..i].iter().all(|b| a.row != b.row && a.word != b.word)));
                assert!(all.iter().all(|a| (a.column + a.word.len()) as f32 * CELL.0 < far.0));
                for lane in 0..LANES {
                    let now = woven(corner, lane, far, t);
                    if let (Some(a), Some(b)) = (last[lane], now) && { let (a, b): (super::Woven, super::Woven) = (a, b); b.age > a.age } { assert_eq!((a.word, a.row, a.column), (b.word, b.row, b.column)); }
                    if let Some(b) = now { seen.insert(b.word); }
                    last[lane] = now;
                }
            } }
            assert!(most > 1 && seen.len() > 8, "{w}: {most}, {}", seen.len());
        }
    }
}
