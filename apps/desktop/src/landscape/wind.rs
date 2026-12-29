//! The wind the pointer makes. A gust is only where, when and how hard: what a tree does at any moment comes out of that, so
//! nothing is kept for each tree and nothing runs when there is none. It spreads to the neighbours as a wave and dies as a spring.
use super::world::{hash, smooth};
use std::time::Instant;

/// How long a gust is felt, with the time it takes to reach the farthest it moves.
const LASTS: f32 = 2.4;
/// Points a second the wave of a gust travels.
const TRAVELS: f32 = 430.0;

struct Gust { x: f32, born: f32, push: f32 }
/// A leaf or a fleck of snow the gust carries.
struct Speck { x: f32, d: f32, vx: f32, vy: f32, born: f32, life: f32, turn: f32, leaf: bool }
#[derive(Default)]
pub struct Wind { gusts: Vec<Gust>, specks: Vec<Speck>, last: Option<(f32, f32, Instant)>, travelled: f32, made: i32 }

/// Pushed, a quarter as far past upright on the way back, and still (1.2 swings a second, as a tree does): from 0, 1 at most.
fn spring(t: f32) -> f32 { if t <= 0.0 { 0.0 } else { (-3.4 * t).exp() * (7.5 * t).sin() * 1.84 } }
/// What moves by itself on the slow clock, without any pointer: now and then a breath crosses the woods.
pub fn breeze(x: f32, t: f32) -> f32 { 1.35 * (t * 1.9 - x * 0.021).sin() * (t * 0.33 - x * 0.006).sin().max(0.0).powi(2) }

impl Wind {
    /// The pointer is at `x`, `d` of the world. `true` when it raised a gust.
    pub fn moved(&mut self, x: f32, d: f32, t: f32, now: Instant) -> bool {
        let Some((lx, ld, at)) = self.last.replace((x, d, now)) else { return false };
        let dt = now.duration_since(at).as_secs_f32();
        // It came back after a while: that is not a movement.
        if dt > 0.25 { self.travelled = 0.0; return false; }
        self.travelled += (x - lx).hypot(d - ld);
        let speed = (x - lx) / dt.max(0.008);
        if self.travelled < 20.0 || speed.abs() < 60.0 { return false; }
        self.travelled = 0.0;
        // High in the sky it is only a breath down here.
        let near = 1.0 - ((-d - 120.0) / 260.0).clamp(0.0, 0.85);
        let push = (speed / 900.0).clamp(-1.0, 1.0) * 6.5 * near;
        self.raise(x, t, push);
        if push.abs() > 1.8 { for _ in 0..1 + (push.abs() > 4.0) as usize { self.carry(x, d.min(-6.0), t, speed * 0.14); } }
        true
    }
    pub fn raise(&mut self, x: f32, t: f32, push: f32) {
        self.gusts.retain(|g| t - g.born < LASTS);
        if self.gusts.len() >= 18 { self.gusts.remove(0); }
        self.gusts.push(Gust { x, born: t, push });
    }
    fn carry(&mut self, x: f32, d: f32, t: f32, vx: f32) {
        self.made += 1;
        let of = |k: i32| hash(self.made, k);
        self.specks.retain(|s| t - s.born < s.life);
        if self.specks.len() >= 36 { self.specks.remove(0); }
        self.specks.push(Speck { x: x + (of(141) - 0.5) * 30.0, d: d + (of(142) - 0.5) * 24.0, vx: vx * (0.6 + 0.8 * of(143)), vy: -18.0 + 26.0 * of(144), born: t, life: 1.0 + of(145), turn: of(146) * 6.0, leaf: of(147) > 0.55 });
    }
    pub fn left(&mut self) { self.last = None; }
    /// How many points the tip of a tall tree at `x` leans at second `t`.
    pub fn bend(&self, x: f32, t: f32) -> f32 {
        self.gusts.iter().map(|g| {
            let far = x - g.x;
            // It carries farther the way it blows.
            let reach = if far * g.push >= 0.0 { 190.0 } else { 80.0 };
            g.push * (-(far / reach).powi(2)).exp() * spring(t - g.born - far.abs() / TRAVELS)
        }).sum::<f32>().clamp(-8.0, 8.0)
    }
    /// The last strong gust that went by `x`: how long ago it got there and how hard it pushed it.
    pub fn shaken(&self, x: f32, t: f32) -> Option<(f32, f32)> {
        self.gusts.iter().rev().find_map(|g| {
            let far = x - g.x;
            let reach = if far * g.push >= 0.0 { 190.0 } else { 80.0 };
            let (strength, ago) = (g.push * (-(far / reach).powi(2)).exp(), t - g.born - far.abs() / TRAVELS);
            (strength.abs() > 1.4 && (0.0..1.5).contains(&ago)).then_some((ago, strength))
        })
    }
    /// Whether anything of it still moves.
    pub fn blowing(&self, t: f32) -> bool { self.gusts.iter().any(|g| t - g.born < LASTS) || self.specks.iter().any(|s| t - s.born < s.life) }
    /// The specks at second `t`: where, how big each way and how strong. Without `leaves` they are all flecks, as of snow.
    pub fn specks(&self, t: f32, leaves: bool) -> impl Iterator<Item = (f32, f32, [f32; 2], f32)> + '_ {
        self.specks.iter().filter_map(move |s| {
            let a = t - s.born;
            if !(0.0..s.life).contains(&a) { return None; }
            let flutter = (a * 8.0 + s.turn).sin();
            let x = s.x + s.vx * a * (1.0 - 0.3 * a / s.life) + 4.0 * flutter;
            let d = (s.d + s.vy * a + 16.0 * a * a).min(-1.0);
            // A leaf turns over as it goes: flat, then on its edge.
            let size = if s.leaf && leaves { if flutter > 0.0 { [3.0, 1.0] } else { [1.0, 2.0] } } else { [1.5, 1.5] };
            Some((x, d, size, 0.5 * (1.0 - a / s.life) * smooth(a / 0.12)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Wind, breeze};
    use std::time::{Duration, Instant};
    #[test]
    fn a_gust_bends_downwind_reaches_the_neighbours_later_and_dies() {
        let mut w = Wind::default();
        let start = Instant::now();
        assert!(!w.moved(0.0, -20.0, 0.0, start));
        assert!(w.moved(40.0, -20.0, 0.0, start + Duration::from_millis(30)));
        let most = |x: f32| (0..200).map(|n| w.bend(x, n as f32 * 0.01)).fold(0.0, f32::max);
        let when = |x: f32| (0..200).find(|&n| w.bend(x, n as f32 * 0.01) > 0.5).unwrap();
        assert!(most(40.0) > 4.0 && most(200.0) > 1.0 && most(200.0) < most(40.0) && most(-160.0) < most(240.0));
        assert!(when(200.0) > when(60.0) + 20);
        // Past upright and back.
        assert!((0..200).any(|n| w.bend(40.0, n as f32 * 0.01) < -1.0));
        assert!(w.bend(40.0, 2.3).abs() < 0.1 && !w.blowing(3.0) && w.blowing(0.5));
        assert!(w.specks(0.3, true).next().is_some() && w.specks(3.0, true).next().is_none());
        // The snow it shakes, where it went by and only for a moment.
        assert!(w.shaken(60.0, 0.3).is_some_and(|(ago, push)| ago > 0.0 && push > 1.4) && w.shaken(60.0, 3.0).is_none() && w.shaken(2000.0, 0.3).is_none());
        // Slow, or after a pause, it is not wind.
        assert!(!w.moved(41.0, -20.0, 1.0, start + Duration::from_secs(2)));
        assert!((0..500).all(|n| breeze(n as f32, n as f32 * 0.07).abs() <= 1.35));
    }
}
