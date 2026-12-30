//! The colours of the series of a chart. The first is the accent of the theme; after it come the ones that are best told apart
//! from those already there, also by who does not tell red from green.
use crate::look::Look;
use gpui::{Hsla, Rgba, rgb};
use std::{cell::RefCell, collections::HashMap};

const LIGHT: [u32; 7] = [0xf47230, 0x00b894, 0xf2a600, 0xee7fac, 0x008a17, 0x6a4ce2, 0xec4647];
const DARK: [u32; 7] = [0xe76624, 0x00a888, 0xd28e05, 0xe24d8b, 0x0aac23, 0x9887ef, 0xeb6263];
/// Two that touch are told apart from here on: by anybody, and by who sees no red or no green.
const PLAIN: f32 = 15.0;
const BLIND: f32 = 8.0;

/// The colour of the series at `index` when the model asks for none.
pub fn series(index: usize, l: Look) -> Hsla {
    thread_local! { static MADE: RefCell<HashMap<(u32, bool), [Hsla; 8]>> = RefCell::default(); }
    let dark = l.paper.l < 0.5;
    let first = Rgba::from(l.hue);
    MADE.with_borrow_mut(|made| made.entry((u32::from(first), dark)).or_insert_with(|| order(first, dark).map(Hsla::from))[index % 8])
}

fn order(first: Rgba, dark: bool) -> [Rgba; 8] {
    let mut left: Vec<Rgba> = if dark { DARK } else { LIGHT }.into_iter().map(rgb).collect();
    let mut out = [first; 8];
    for i in 1..8 {
        // Before it goes the last one, which it touches; the accent stays in sight of them all.
        let room = |c: &Rgba| apart(*c, out[i - 1]).min(apart(*c, first));
        let best = left.iter().position(|c| room(c) >= 1.0).unwrap_or_else(|| (0..left.len()).max_by(|&a, &b| room(&left[a]).total_cmp(&room(&left[b]))).unwrap_or(0));
        out[i] = left.remove(best);
    }
    out
}

/// How far apart two colours are: from 1 on they are told apart by everybody.
fn apart(a: Rgba, b: Rgba) -> f32 {
    // Machado, 2009: without red and without green.
    const PROTAN: [[f32; 3]; 3] = [[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]];
    const DEUTAN: [[f32; 3]; 3] = [[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]];
    let linear = |c: Rgba| [c.r, c.g, c.b].map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    let seen = |m: &[[f32; 3]; 3], c: [f32; 3]| m.map(|r| (r[0] * c[0] + r[1] * c[1] + r[2] * c[2]).clamp(0.0, 1.0));
    let far = |a: [f32; 3], b: [f32; 3]| { let (a, b) = (lab(a), lab(b)); (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt() * 100.0 };
    let (a, b) = (linear(a), linear(b));
    (far(a, b) / PLAIN).min([PROTAN, DEUTAN].iter().map(|m| far(seen(m, a), seen(m, b)) / BLIND).fold(f32::INFINITY, f32::min))
}
/// OKLab, from linear light.
fn lab([r, g, b]: [f32; 3]) -> [f32; 3] {
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s, 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s, 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s]
}

#[cfg(test)]
mod tests {
    use super::{apart, order, rgb};
    #[test]
    fn the_first_series_are_told_apart_with_any_accent() {
        for (turn, dark) in (0..36).flat_map(|t| [(t, false), (t, true)]) {
            let accent = gpui::hsla(turn as f32 / 36.0, 0.65, if dark { 0.7 } else { 0.42 }, 1.0);
            let all = order(accent.into(), dark);
            for i in 1..4 { assert!(apart(all[i - 1], all[i]) >= 1.0, "{turn} {dark} {i}: {}", apart(all[i - 1], all[i])); }
        }
    }
    #[test]
    fn red_and_green_are_near_for_who_does_not_tell_them() {
        assert!(apart(rgb(0xe24d8b), rgb(0x00a888)) < 1.0 && apart(rgb(0xe76624), rgb(0x00a888)) >= 1.0);
    }
}
