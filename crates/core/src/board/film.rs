//! The maths of a film (`FilmCut` in Swift): where each clip is, how big the picture is and how a time is said.

/// Where a clip is in the film, in seconds.
#[derive(Clone, PartialEq, Debug)]
pub struct Span { pub id: String, pub start: f64, pub length: f64, pub fade: f64 }
impl Span { pub fn end(&self) -> f64 { self.start + self.length } }
/// How long each one lasts and where it starts. A fade takes its time from both clips, never more than half of the shorter one.
pub fn spans(lengths: &[(String, f64, f64)]) -> Vec<Span> {
    let mut at = 0.0;
    lengths.iter().enumerate().map(|(i, (id, length, fade))| {
        let before = if i > 0 { lengths[i - 1].1 } else { 0.0 };
        let fade = if i > 0 { fade.min(before / 2.0).min(length / 2.0).max(0.0) } else { 0.0 };
        let span = Span { id: id.clone(), start: at - fade, length: *length, fade };
        at += length - fade;
        span
    }).collect()
}
pub fn length(spans: &[Span]) -> f64 { spans.last().map_or(0.0, Span::end) }
pub fn size(ratio: &str, tallest: f64) -> (f64, f64) {
    let short: f64 = if tallest > 900.0 { 1080.0 } else { 720.0 };
    let Some((a, b)) = super::sides(ratio) else { return (1280.0, 720.0) };
    let k = a / b;
    let (w, h) = if k >= 1.0 { (short * k, short) } else { (short, short / k) };
    ((w / 2.0).round() * 2.0, (h / 2.0).round() * 2.0)
}
/// «6 s», «3,5 s» or «1:04».
pub fn short(seconds: f64) -> String {
    let tenths = (seconds * 10.0).round() as i64;
    if tenths >= 600 { let s = tenths / 10; return format!("{}:{:02}", s / 60, s % 60); }
    if tenths % 10 == 0 { format!("{} s", tenths / 10) } else { format!("{},{} s", tenths / 10, tenths % 10) }
}
/// «m:ss,d», as the clock of the editor says it.
pub fn clock(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0).round() as i64;
    format!("{}:{:02},{}", tenths / 600, (tenths / 10) % 60, tenths % 10)
}

/// What of a clip is used, in seconds of its own. A picture has no length of its own: `to` is how long it stays.
pub fn range(from: f64, to: Option<f64>, whole: f64, still: bool) -> (f64, f64) {
    if still { return (0.0, to.unwrap_or(super::STILL)); }
    (from.min(whole), to.map_or(whole, |t| t.min(whole)))
}
/// The longest a picture can be asked to stay.
pub const LONGEST_STILL: f64 = 60.0;
/// Trimming by an end: `by` is how far it was dragged, in seconds. Never shorter than a third of a second nor past the file.
pub fn trim(old: (f64, f64), by: f64, whole: f64, first: bool) -> (f64, f64) {
    if first { ((old.0 + by).min(old.1 - 0.3).max(0.0), old.1) } else { (old.0, (old.1 + by).min(whole).max(old.0 + 0.3)) }
}
/// Where a clip can be split at that moment of the film: its place and how far into it, with enough left at both sides.
pub fn here(spans: &[Span], time: f64) -> Option<(usize, f64)> {
    let i = spans.iter().rposition(|s| s.start <= time && time < s.end())?;
    let into = time - spans[i].start;
    (into > 0.25 && spans[i].length - into > 0.25).then_some((i, into))
}
/// Cuts one clip into two that play as the one did. The second gets `id`. Says `false` when there is no such clip.
pub fn split(shots: &mut Vec<super::Shot>, of: &str, into: f64, now: (f64, f64), still: bool, id: &str) -> bool {
    let Some(i) = shots.iter().position(|s| s.id == of) else { return false };
    let mut rest = shots[i].clone();
    (rest.id, rest.fade) = (id.into(), None);
    rest.from = if still { 0.0 } else { now.0 + into };
    if still { rest.to = Some(now.1 - into); }
    shots[i].to = Some(if still { into } else { now.0 + into });
    shots.insert(i + 1, rest);
    true
}
/// The place a clip dragged `by` seconds goes to, among the others: after those whose middle it has passed.
pub fn spot(spans: &[Span], of: &str, by: f64) -> usize {
    let Some(s) = spans.iter().find(|s| s.id == of) else { return 0 };
    let middle = s.start + s.length / 2.0 + by;
    spans.iter().filter(|o| o.id != of && o.start + o.length / 2.0 < middle).count()
}
/// Puts a clip in the place `spot` of those in sight; the ones not made yet stay where they were. The first never fades in.
pub fn move_to(shots: &mut Vec<super::Shot>, of: &str, spot: usize, seen: &[String]) {
    let Some(from) = shots.iter().position(|s| s.id == of) else { return };
    let shot = shots.remove(from);
    let others: Vec<&String> = seen.iter().filter(|s| *s != of).collect();
    let next = others.get(spot).and_then(|id| shots.iter().position(|s| &s.id == *id)).unwrap_or(shots.len());
    shots.insert(next, shot);
    shots[0].fade = None;
}
/// The points of a second in the timeline that shows `length` seconds in this width.
pub fn each(width: f64, length: f64) -> f64 { ((width - 32.0) / length.max(1.0)).clamp(26.0, 120.0) }
/// The seconds between two marks of the ruler.
pub fn step(each: f64) -> f64 { if each > 60.0 { 1.0 } else if each > 34.0 { 2.0 } else { 5.0 } }
/// «6 s», «2.5 s» or «1:04», as the ruler and the clips say it.
pub fn brief(seconds: f64) -> String {
    let t = seconds.max(0.0);
    if t >= 60.0 { let s = t as u64; return format!("{}:{:02}", s / 60, s % 60); }
    if (t - t.round()).abs() < 0.05 { format!("{} s", t.round() as u64) } else { format!("{} s", format!("{t:.1}").replace('.', ",")) }
}
/// How the picture of a clip, `natural` in size and turned by `turn` (`a b c d tx ty`), fills the frame of the film from its middle.
pub fn cover(natural: (f64, f64), turn: [f64; 6], frame: (f64, f64)) -> [f64; 6] {
    let [a, b, c, d, tx, ty] = turn;
    let corners = [(0.0, 0.0), (natural.0, 0.0), (0.0, natural.1), natural].map(|(x, y)| (a * x + c * y + tx, b * x + d * y + ty));
    let low = corners.iter().fold((f64::MAX, f64::MAX), |m, p| (m.0.min(p.0), m.1.min(p.1)));
    let high = corners.iter().fold((f64::MIN, f64::MIN), |m, p| (m.0.max(p.0), m.1.max(p.1)));
    let (w, h) = (high.0 - low.0, high.1 - low.1);
    let k = (frame.0 / w.max(1.0)).max(frame.1 / h.max(1.0));
    [a * k, b * k, c * k, d * k, (tx - low.0) * k + (frame.0 - w * k) / 2.0, (ty - low.1) * k + (frame.1 - h * k) / 2.0]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_fade_takes_from_both_clips() {
        let all = spans(&[("a".into(), 4.0, 1.0), ("b".into(), 2.0, 3.0), ("c".into(), 6.0, 0.0)]);
        assert_eq!(all.iter().map(|s| (s.start, s.fade)).collect::<Vec<_>>(), [(0.0, 0.0), (3.0, 1.0), (5.0, 0.0)]);
        assert_eq!(length(&all), 11.0);
        assert_eq!((size("16:9", 1080.0), size("9:16", 720.0), size("x", 0.0)), ((1920.0, 1080.0), (720.0, 1280.0), (1280.0, 720.0)));
        assert_eq!((short(3.0), short(3.46), short(64.0), clock(64.25)), ("3 s".into(), "3,5 s".into(), "1:04".into(), "1:04,3".into()));
    }
    #[test]
    fn a_clip_is_trimmed_split_and_moved() {
        use super::super::Shot;
        assert_eq!(range(1.0, None, 4.0, false), (1.0, 4.0));
        assert_eq!(range(1.0, Some(9.0), 4.0, true), (0.0, 9.0));
        assert_eq!((trim((1.0, 4.0), 5.0, 6.0, true), trim((1.0, 4.0), 5.0, 6.0, false), trim((0.0, 4.0), -9.0, 6.0, false)), ((3.7, 4.0), (1.0, 6.0), (0.0, 0.3)));
        let all = spans(&[("a".into(), 4.0, 0.0), ("b".into(), 2.0, 1.0)]);
        assert_eq!((here(&all, 2.0), here(&all, 0.1), here(&all, 4.5)), (Some((0, 2.0)), None, Some((1, 1.5))));
        let shot = |id: &str| Shot { id: id.into(), piece: id.into(), ..Shot::default() };
        let mut shots = vec![shot("a"), shot("b")];
        shots[0].fade = Some(0.6);
        assert!(split(&mut shots, "a", 1.5, (1.0, 5.0), false, "c") && !split(&mut shots, "x", 1.0, (0.0, 1.0), false, "d"));
        assert_eq!((shots[0].to, shots[1].from, shots[1].to, shots[1].fade, shots[1].piece.as_str()), (Some(2.5), 2.5, None, None, "a"));
        let mut still = vec![shot("p")];
        split(&mut still, "p", 1.0, (0.0, 3.0), true, "q");
        assert_eq!((still[0].to, still[1].from, still[1].to), (Some(1.0), 0.0, Some(2.0)));
        assert_eq!((spot(&all, "a", 3.0), spot(&all, "a", 0.0), spot(&all, "b", -5.0)), (1, 0, 0));
        let mut three = vec![shot("a"), shot("x"), shot("b")];
        three[2].fade = Some(0.6);
        move_to(&mut three, "b", 0, &["a".into(), "b".into()]);
        assert_eq!((three.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), three[0].fade), (vec!["b", "a", "x"], None));
    }
    #[test]
    fn the_timeline_and_the_frame_are_measured() {
        assert_eq!((each(964.0, 10.0), each(330.0, 100.0), each(964.0, 2.0)), (93.2, 26.0, 120.0));
        assert_eq!((step(93.0), step(40.0), step(26.0)), (1.0, 2.0, 5.0));
        assert_eq!((brief(3.0), brief(2.45001), brief(75.0)), ("3 s".into(), "2,5 s".into(), "1:15".into()));
        // A square clip in a wide frame is cut above and below; one turned a quarter still fills it.
        assert_eq!(cover((100.0, 100.0), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], (200.0, 100.0)), [2.0, 0.0, 0.0, 2.0, 0.0, -50.0]);
        assert_eq!(cover((200.0, 100.0), [0.0, 1.0, -1.0, 0.0, 100.0, 0.0], (100.0, 200.0)), [0.0, 1.0, -1.0, 0.0, 100.0, 0.0]);
    }
}
