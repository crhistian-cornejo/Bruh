//! The geometric bodies of `forms` as the face of an agent. They live as the heads do (the same gestures at rest, the same turn at work),
//! but are drawn as vectors: the renderer of Bruh only knows heads.
use super::forms::{self, FORMS};
use bruh_figure::{Mood, Pose, rest, work};

/// What is seen around the box of a hundred: with it a body is as big as a head, and has where to lean.
const ROOM: f32 = 11.0;
/// How each is kept and called, in the order of `FORMS`.
pub const NAMES: [(&str, &str); 12] = [
    ("cell", mark!("Hexágono")), ("diamond", mark!("Rombo")), ("wedge", mark!("Triángulo")), ("cross", mark!("Cruz")),
    ("step", mark!("Escalón")), ("bridge", mark!("Puente")), ("clover", mark!("Trébol")), ("capsule", mark!("Cápsula")),
    ("wheel", mark!("Engranaje")), ("leaf", mark!("Hoja")), ("crown", mark!("Corona")), ("spool", mark!("Carrete")),
];

/// Where it looks and leans, how open its eyes are and how much it smiles.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand { look: [f32; 2], tilt: f32, open: f32, smile: f32 }
pub fn still(p: &Pose) -> Stand { Stand { look: p.look, tilt: p.tilt, open: 1.0, smile: 0.0 } }
/// The frames of a gesture (`rest::frames`). The first is the still picture.
pub fn resting(p: &Pose, kind: usize, count: usize) -> Vec<Stand> {
    (0..count).map(|n| {
        let g = rest::gesture(kind, n as f32 / count as f32, p.look);
        Stand { look: [p.look[0] + g.look[0], p.look[1] + g.look[1]], tilt: p.tilt + g.look[2], open: g.open, smile: g.smile }
    }).collect()
}
/// The frames of the turn at work (`work::frames`).
pub fn working(p: &Pose, count: usize) -> Vec<Stand> {
    (0..count).map(|n| { let t = n as f32 / count as f32; let [x, y, lean] = work::gaze(t); Stand { look: [x, y], tilt: p.tilt + lean, open: work::open(t), smile: 0.0 } }).collect()
}

/// One eye around its own middle; `side` is under zero for the left one.
fn eye(mood: Mood, s: Stand, side: f32) -> String {
    let smile = if matches!(mood, Mood::Warm | Mood::Delighted) { 1.0 } else { s.smile };
    // On its way to a smile it closes first, and then it bends.
    if smile > 0.5 { let bow = 14.0 * (smile * 2.0 - 1.0); return format!(r#"<path class="l" d="M-7.5 {b:.2}Q0 {:.2} 7.5 {b:.2}"/>"#, 4.0 - bow, b = 4.0 * (smile * 2.0 - 1.0)); }
    let (w, h): (f32, f32) = match mood { Mood::Listening => (14.0, 24.0), Mood::Curious => if side < 0.0 { (12.0, 18.0) } else { (14.0, 24.0) }, Mood::Startled => (16.0, 26.0), Mood::Thinking => (13.0, 19.0), _ => (13.0, 21.0) };
    let h = (h * s.open * (1.0 - 1.7 * smile)).max(3.0);
    match mood {
        Mood::Deflated => { let (a, b) = if side < 0.0 { (4.0, -3.0) } else { (-3.0, 4.0) }; format!(r#"<path class="l" d="M-6.5 {a}L6.5 {b}"/>"#) }
        // A lid falls over it: towards the nose when it is cross, and away from it when it doubts.
        Mood::Angry | Mood::Unsure if h > 8.0 => {
            let (inner, outer) = if mood == Mood::Angry { (0.52, 0.16) } else { (0.22, 0.46) };
            let (l, r) = if side < 0.0 { (outer, inner) } else { (inner, outer) };
            let at = |k: f32| h * (k - 0.5);
            format!(r#"<path d="M-7 {:.2}L7 {:.2}V{y:.2}A7 7 0 0 1 -7 {y:.2}Z"/>"#, at(l), at(r), y = (h / 2.0 - 7.0).max(at(l.max(r))))
        }
        _ => format!(r#"<rect x="{:.2}" y="{:.2}" width="{w}" height="{h:.2}" rx="{:.2}"/>"#, -w / 2.0, -h / 2.0, (w / 2.0).min(h / 2.0)),
    }
}
fn drawing(form: usize, colors: [u32; 7], pale: bool, mood: Mood, s: Stand, small: bool) -> String {
    let f = &FORMS[form % FORMS.len()];
    // Leaning as much as a head it would no longer be told which body it is.
    let lean = s.tilt.to_degrees() * 0.55;
    let (grown, apart) = if small { (1.22, 1.06) } else { (1.0, 1.0) };
    let ink = if pale { "#14251c" } else { "#ffffff" };
    let (x, y) = (f.x + s.look[0] * 6.0, f.y + s.look[1] * 5.0);
    let eyes: String = [-1.0, 1.0].map(|side| format!(r#"<g transform="translate({:.2} {y:.2}) scale({grown})">{}</g>"#, x + side * f.half * apart, eye(mood, s, side))).concat();
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{o} {o} {b} {b}"><style>.l{{fill:none;stroke:{ink};stroke-width:6;stroke-linecap:round}}</style><g transform="rotate({lean:.2} 50 54)">{}<g fill="{ink}">{eyes}</g></g></svg>"#,
        forms::skin(&f.line, colors), o = -ROOM, b = 100.0 + 2.0 * ROOM)
}
/// Its picture, `side` pixels wide, as the renderer gives its own: BGRA and multiplied by its alpha.
pub fn picture(form: usize, colors: [u32; 7], pale: bool, mood: Mood, s: Stand, side: u32, small: bool) -> Option<Vec<u8>> {
    forms::pixels(&drawing(form, colors, pale, mood, s, small), side)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crew::avatar;
    const SIDE: usize = 104;
    fn alpha(p: &[u8]) -> Vec<u8> { p.chunks_exact(4).map(|p| p[3]).collect() }
    #[test]
    fn no_body_is_cut_in_any_mood_nor_in_any_moment() {
        for form in 0..NAMES.len() { for portrait in 0..=9u8 {
            let n = avatar::with_portrait(avatar::dressed(portrait as usize, avatar::SHAPES.len() + form + 1, 0), portrait);
            let mut all = vec![];
            for mood in Mood::ALL { all.push((mood, still(&avatar::pose(n, mood)))); }
            let calm = avatar::pose(n, Mood::Calm);
            for kind in 0..rest::KINDS { all.extend(resting(&calm, kind, 7).into_iter().map(|s| (calm.mood, s))); }
            all.extend(working(&calm, 9).into_iter().map(|s| (Mood::Thinking, s)));
            for (mood, s) in all {
                let p = picture(form, avatar::colors(n), false, mood, s, SIDE as u32, true).unwrap();
                let a = alpha(&p);
                for i in 0..SIDE { for at in [i, i * SIDE, i * SIDE + SIDE - 1, SIDE * (SIDE - 1) + i] { assert!(a[at] < 8, "{} {mood:?} {s:?}", NAMES[form].0); } }
                // The eyes are the only white there is, and are always there.
                assert!(p.chunks_exact(4).filter(|p| p.iter().all(|c| *c > 250)).count() > 12, "{} {mood:?} {s:?}", NAMES[form].0);
            }
        } }
    }
    #[test]
    fn a_gesture_begins_as_the_still_picture_and_goes_without_jumps() {
        let p = avatar::pose(avatar::dressed(4, avatar::SHAPES.len() + 1, 0), Mood::Calm);
        for kind in 0..rest::KINDS { assert_eq!(resting(&p, kind, 36)[0], still(&p)); }
        let all = working(&p, 96);
        for n in 0..96 { let (a, b) = (all[n], all[(n + 1) % 96]); assert!((a.look[0] - b.look[0]).abs() < 0.5 && (a.tilt - b.tilt).abs() < 0.1, "{n}"); }
    }
}
