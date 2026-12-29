//! What is over the land and what flies in it, each a matter of the second it is: stars that twinkle, slow clouds, the moon or the
//! sun, now and then some birds by day, fireflies by night. The sky does not slide with the chat as much as the land does, which
//! gives it its distance.
use super::world::{fraction, hash, smooth};

/// A point of light or a mote: where (`x` from the middle of the sky or of the land, `y` from the top or `d` from the ground),
/// how big each way and how strong.
pub type Mote = (f32, f32, [f32; 2], f32);

/// Stars over `wide` points, down to a little over the middle of the height; `y` from the top.
pub fn stars(t: f32, wide: f32, foot: f32, full: bool) -> impl Iterator<Item = Mote> {
    // By how wide the sky is, so that a narrow window is not crowded.
    let count = if full { (wide / 17.0) as i32 } else { (wide / 40.0) as i32 };
    (0..count).flat_map(move |n| {
        // Each has its place in points from the middle, the same in any window.
        let x = ((hash(n, 201) - 0.5) * 2400.0 * 0.5 + (hash(n, 207) - 0.5) * wide * 0.5).round();
        let y = (46.0 + hash(n, 202).powf(1.3) * foot * 0.5).round();
        let own = 0.5 + 0.5 * (t * (0.6 + 1.3 * hash(n, 203)) + n as f32 * 2.4).sin();
        let strong = hash(n, 205);
        let light = 0.10 + 0.34 * own * own * strong;
        // A few are bright, with four short rays that come and go.
        let cross = hash(n, 204) > 0.93;
        let core = (x, y, if hash(n, 204) > 0.72 { [1.5, 1.5] } else { [1.0, 1.0] }, light + if cross { 0.14 } else { 0.0 });
        let ray = if cross { light * own } else { 0.0 };
        [core, (x - 2.0, y, [1.5, 1.0], ray * 0.6), (x + 2.0, y, [1.5, 1.0], ray * 0.6), (x, y - 2.0, [1.0, 1.5], ray * 0.6), (x, y + 2.0, [1.0, 1.5], ray * 0.6)].into_iter().filter(|m| m.3 > 0.02)
    })
}

/// By night fireflies over the meadow, by day seeds in the air; `d` from the ground.
pub fn motes(t: f32, dark: bool, full: bool) -> impl Iterator<Item = Mote> {
    (0..if full { 14 } else { 4 }).flat_map(move |n| {
        let (a, b) = (hash(n, 211), hash(n, 212));
        let span = if full { 1300.0 } else { 420.0 };
        if dark {
            let x = (a - 0.5) * span + 26.0 * (t * 0.23 + b * 9.0).sin();
            let d = -10.0 - 44.0 * b - 9.0 * (t * 0.41 + a * 7.0).sin();
            let glow = (t * 0.7 + a * 11.0).sin().max(0.0).powi(2);
            [(x - 1.5, d - 1.5, [5.0, 5.0], 0.12 * glow), (x, d, [2.0, 2.0], 0.62 * glow)]
        } else {
            let x = (a * span + t * (7.0 + 5.0 * b)).rem_euclid(span) - span / 2.0;
            let d = -24.0 - 80.0 * b + 8.0 * (t * 0.6 + a * 8.0).sin();
            [(x, d, [1.5, 1.5], 0.28), (x + 1.5, d - 1.5, [1.0, 1.0], 0.16)]
        }
    }).filter(|m| m.3 > 0.02)
}

/// Where a click raised a little dust, `ago` seconds ago; `from` is its height, `d` from the ground.
pub fn dust(x: f32, from: f32, ago: f32) -> impl Iterator<Item = Mote> {
    (0..11).filter(move |_| (0.0..0.9).contains(&ago)).map(move |n| {
        let (go, up, phase) = ((hash(n, 221) - 0.5) * 94.0, 16.0 + 28.0 * hash(n, 222), ago / 0.9);
        (x + go * (1.0 - (1.0 - phase).powi(2)), from - up * (std::f32::consts::PI * phase).sin(), [2.0, 2.0], 0.65 * (1.0 - phase))
    })
}

/// The clouds: which drawing, where its left is from the middle of the sky, and its top as a part of the height to the ground.
pub fn clouds(t: f32, wide: f32) -> impl Iterator<Item = (usize, f32, f32)> {
    let span = wide + 2.0 * super::engrave::CLOUD[0];
    [(0, 0.16, 0.13, 3.2), (1, 0.55, 0.29, 2.1), (2, 0.86, 0.08, 2.6), (3, 0.34, 0.20, 1.7)].into_iter().map(move |(which, from, high, speed)| {
        (which, (from * span + t * speed).rem_euclid(span) - span / 2.0 - super::engrave::CLOUD[0] / 2.0, high)
    })
}

/// The way of the moon and of the sun: how far to the side and down from its place, and how strong, with `gone` from 0, up there, to 1.
/// The sun goes down on one side and the moon comes up on the other; on the way back the same, so that turning round halfway is natural.
pub fn path(night: bool, gone: f32) -> (f32, f32, f32) {
    let side = if night { -84.0 } else { 46.0 };
    (side * gone, 128.0 * gone * gone, 1.0 - smooth(gone / 0.72))
}

/// A little rain under one of the clouds, every so often and always the same for the same second: `x` from the middle of the sky,
/// `y` from the top. It begins and ends by itself, thin enough to be found rather than seen.
const SHOWER: f32 = 46.0;
const POURS: f32 = 19.0;
/// The turn of the shower at `t` and how strong it is, from 0 to 1.
pub fn pouring(t: f32) -> (i32, f32) {
    let turn = (t / SHOWER).floor();
    let ago = t - turn * SHOWER - 6.0;
    (turn as i32, smooth(ago / 3.5) * smooth((POURS - ago) / 5.0))
}
pub fn rain(t: f32, wide: f32, foot: f32) -> impl Iterator<Item = Mote> {
    let (turn, strong) = pouring(t);
    // Of the clouds, one that is inside of the sky all the while it rains.
    let cloud = clouds(t, wide).filter(|c| strong > 0.0 && c.1 > 40.0 - wide / 2.0 && c.1 < wide / 2.0 - 260.0).nth(0);
    let [across, tall] = super::engrave::CLOUD;
    cloud.into_iter().flat_map(move |(which, left, part)| {
        let top = 24.0 + part * foot + tall - 7.0;
        (0..30).map(move |n| {
            let own = |salt: i32| hash(n + 40 * which as i32, 241 + salt);
            // Each falls again and again, every time a little to one side of the last.
            let fall = t * (0.62 + 0.3 * own(0)) + own(1);
            let round = fall.floor() as i32;
            let gone = fall - round as f32;
            let x = left + across * (0.2 + 0.6 * hash(n * 7 + round, 247 + turn)) - gone * 7.0;
            // It fades in under the cloud and into the air long before the land.
            let level = 0.35 * strong * smooth(gone / 0.12) * smooth((1.0 - gone) / 0.55) * (0.5 + 0.5 * own(2));
            (x, top + gone * 118.0, [1.0, 5.0 + 4.0 * own(3)], level)
        })
    })
}

/// A few birds that cross the day sky every so often: where each is (`x` from the middle, `y` as a part of the height) and the
/// drawing of its wings.
pub fn birds(t: f32, wide: f32) -> impl Iterator<Item = (f32, f32, usize)> {
    const EVERY: f32 = 37.0;
    const TAKES: f32 = 17.0;
    let turn = (t / EVERY).floor() as i32;
    let at = (t - turn as f32 * EVERY - 2.0) / TAKES;
    let right = hash(turn, 231) > 0.5;
    let high = 0.16 + 0.16 * hash(turn, 232);
    (0..4).filter(move |_| (0.0..1.0).contains(&at)).map(move |n| {
        let back = [0.0, 17.0, 24.0, 43.0][n];
        let go = at * (wide + 120.0) - (wide + 120.0) / 2.0 - back;
        let x = if right { go } else { -go };
        let y = high + [0.0, 0.026, -0.022, 0.012][n] + 0.012 * (t * 0.9 + n as f32).sin();
        // Beats and then glides.
        let wing = fraction(t * 1.7 + n as f32 * 0.37);
        (x, y, if smooth((fraction(t / 4.0 + n as f32 * 0.21) - 0.7) * 10.0) > 0.5 { 1 } else if wing < 0.3 { 0 } else if wing < 0.5 { 1 } else if wing < 0.8 { 2 } else { 1 })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dust_starts_at_the_click_and_fades_away() {
        assert!(dust(250.0, -40.0, 0.0).all(|(x, y, _, _)| (x, y) == (250.0, -40.0)));
        assert!(dust(250.0, -40.0, 0.45).all(|(_, y, _, strong)| y < -40.0 && strong > 0.0));
    }
    #[test]
    fn the_sun_sets_as_the_moon_rises() {
        assert_eq!((path(true, 0.0), path(false, 0.0)), ((0.0, 0.0, 1.0), (0.0, 0.0, 1.0)));
        let (sun, moon) = (path(false, 1.0), path(true, 1.0));
        assert!(sun.0 > 0.0 && moon.0 < 0.0 && sun.1 > 100.0 && (sun.2, moon.2) == (0.0, 0.0));
    }
    #[test]
    fn it_rains_little_and_not_always() {
        assert_eq!((pouring(0.0).1, pouring(5.0).1, pouring(40.0).1), (0.0, 0.0, 0.0));
        assert!(pouring(14.0).1 > 0.99 && rain(0.0, 1200.0, 500.0).count() == 0);
        for second in 0..400 { for drop in rain(second as f32 * 0.7, 1200.0, 500.0) { assert!(drop.3 <= 0.42 && drop.0.abs() < 640.0); } }
    }
    #[test]
    fn the_sky_keeps_its_count() {
        assert!(stars(3.0, 1600.0, 700.0, true).count() < 260);
        assert!(motes(3.0, true, true).count() <= 28 && dust(0.0, -7.0, 0.3).count() == 11 && dust(0.0, -7.0, 1.0).count() == 0);
        assert_eq!(birds(0.0, 900.0).count(), 0);
        assert_eq!(birds(8.0, 900.0).count(), 4);
        assert!(clouds(500.0, 900.0).all(|c| c.1.abs() < 900.0));
    }
}
