//! What repeats for ever: it asks to be drawn again a few times a second, only while it is on the screen, and all of a kind stay in
//! step because their moment comes from one clock.
use gpui::*;
use std::{sync::LazyLock, time::{Duration, Instant}};

static BORN: LazyLock<Instant> = LazyLock::new(Instant::now);
/// Seconds since the app started drawing them.
pub fn clock() -> f64 { BORN.elapsed().as_secs_f64() }
/// Where a turn of `period` seconds is, from 0 to 1.
pub fn turn(period: f64) -> f32 { (clock() % period / period) as f32 }

/// The script that measures pretends the window is in sight, with the screen locked.
#[cfg(feature = "puppet")]
pub static SEEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn seen(window: &Window) -> bool {
    #[cfg(feature = "puppet")]
    if SEEN.load(std::sync::atomic::Ordering::Relaxed) { return true; }
    window.is_visible()
}

/// The instants at which small things move, for all of them the same. Each drawing is of the whole window, so three rings that turn at
/// their own moments cost three drawings where one is enough.
const STEP: f64 = 1.0 / 24.0;
/// How long until the instant shared by all that is nearest to a turn of `fps`, told `now` in seconds. What goes faster than the
/// steps is on its own.
fn until(now: f64, fps: f64) -> f64 {
    if fps > 1.0 / STEP + 6.0 { return 1.0 / fps; }
    // Counted from the step it is drawn in and not from the end of the drawing: else a slow one would skip a step each time.
    let steps = (now / STEP).floor() + (1.0 / fps / STEP).round().max(1.0);
    // Never so near that the drawing in course is the one that gets it.
    let wait = steps * STEP - now;
    if wait < STEP * 0.25 { wait + STEP } else { wait }
}
/// How long something that goes at `fps` waits: less often to spare the battery, and hardly ever where nobody sees it.
pub fn wait(fps: f32, window: &Window) -> Duration {
    if !seen(window) { return Duration::from_millis(500); }
    let fps = if super::power::saving() { fps.min(12.0) } else { fps };
    Duration::from_secs_f64(until(clock(), fps as f64))
}

#[derive(Default)]
struct Beat(Option<Task<()>>);

/// Draws the view it is called in again in a moment. When it stops being called, it stops.
pub fn again(id: ElementId, fps: f32, window: &mut Window, cx: &mut App) {
    let beat = window.use_keyed_state(id, cx, |_, _| Beat::default());
    if beat.read(cx).0.is_some() { return; }
    // Behind other windows nobody sees it: it only looks now and then whether that changed.
    let wait = wait(fps, window);
    let weak = beat.downgrade();
    let task = cx.spawn(async move |cx| {
        cx.background_executor().timer(wait).await;
        let _ = weak.update(cx, |beat, cx| { beat.0 = None; cx.notify(); });
    });
    beat.update(cx, |beat, _| beat.0 = Some(task));
}

/// Draws the view it is called in again when somebody comes back to the computer. Until then it only asks, without drawing.
pub fn when_back(id: ElementId, window: &mut Window, cx: &mut App) {
    let beat = window.use_keyed_state(id, cx, |_, _| Beat::default());
    if beat.read(cx).0.is_some() { return; }
    let weak = beat.downgrade();
    let task = cx.spawn(async move |cx| {
        while super::power::resting() { cx.background_executor().timer(Duration::from_millis(400)).await; }
        let _ = weak.update(cx, |beat, cx| { beat.0 = None; cx.notify(); });
    });
    beat.update(cx, |beat, _| beat.0 = Some(task));
}

#[cfg(test)]
mod tests {
    use super::{STEP, until};
    #[test]
    fn what_is_small_moves_at_the_same_instants() {
        for n in 0..400 {
            let now = n as f64 * 0.0137;
            for fps in [14.0, 20.0, 24.0, 30.0] {
                let at = (now + until(now, fps)) / STEP;
                assert!((at - at.round()).abs() < 1e-6, "{fps} at {now}");
                assert!(until(now, fps) > STEP * 0.2 && until(now, fps) < 1.0 / fps + STEP * 1.3, "{fps} at {now}: {}", until(now, fps));
            }
        }
        // However long each drawing takes, the pace is the same.
        for (fps, goes) in [(14.0, 12.0), (20.0, 24.0), (24.0, 24.0), (30.0, 24.0)] {
            for slow in [0.002, 0.012, 0.028] {
                let (mut now, mut times) = (0.001, 0);
                while now < 10.0 { now += slow; now += until(now, fps) + 0.001; times += 1; }
                assert!((times as f64 / 10.0 - goes).abs() < 0.5, "{fps} with drawings of {slow}: {times}");
            }
        }
        // What is quicker keeps its own pace.
        assert_eq!(until(0.3, 60.0), 1.0 / 60.0);
    }
}
