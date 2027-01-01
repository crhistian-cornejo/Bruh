//! What the project is written in, at the foot of its files: a bar with the part of each language, and under it their names.
use crate::{look::*, speech::tip::Named as _};
use bruh_core::languages::Share;
use gpui::{prelude::*, *};

/// How many have a name of their own; what is left goes together.
const NAMED: usize = 5;
/// Less than this is not seen in the bar.
const LEAST: f32 = 0.01;

struct Part { name: SharedString, color: Hsla, part: f32 }

/// The ones that are seen, and last all the others as one.
fn parts(all: &[Share], l: &Look) -> Vec<Part> {
    let many = all.iter().take_while(|s| s.part >= LEAST).count().min(NAMED);
    // One alone is told by its name.
    let many = if all.len() == many + 1 { all.len() } else { many };
    let mut seen: Vec<Part> = all[..many].iter().map(|s| Part { name: s.name.into(), color: ink(s.color, l.paper.l < 0.5), part: s.part }).collect();
    let rest: f32 = all[many..].iter().map(|s| s.part).sum();
    if rest > 0.0 { seen.push(Part { name: t!("Otros").into(), color: l.ink.opacity(0.28), part: rest }); }
    seen
}
/// The colour of a language, never as dark or as light as what is behind it.
fn ink(color: u32, dark: bool) -> Hsla {
    let mut c: Hsla = rgb(color).into();
    c.l = if dark { c.l.max(0.46) } else { c.l.min(0.62) };
    c
}
fn told(part: f32) -> String { if part < LEAST { "<1 %".into() } else { format!("{} %", (part * 100.0).round()) } }

pub fn bar(all: &[Share], cx: &App) -> Option<AnyElement> {
    if all.is_empty() { return None; }
    let l = Look::of(cx);
    let parts = parts(all, &l);
    let last = parts.len() - 1;
    let line = div().w_full().flex().gap(px(2.0)).children(parts.iter().enumerate().map(|(n, p)| {
        // Taller than what is seen, for the pointer to find it.
        div().id(("language", n)).h(px(14.0)).flex().items_center().flex_basis(relative(p.part)).flex_shrink(1.0).min_w(px(4.0))
            .child(div().w_full().h(px(6.0)).bg(p.color).when(n == 0, |d| d.rounded_l(px(3.0))).when(n == last, |d| d.rounded_r(px(3.0))))
            .says(p.name.clone(), told(p.part))
    }));
    let names = div().w_full().flex().flex_wrap().gap_x(px(12.0)).gap_y(px(3.0)).children(parts.iter().map(|p| {
        div().flex().flex_none().items_center().gap(px(5.0))
            .child(div().size(px(7.0)).flex_none().rounded_full().bg(p.color))
            .child(div().text_color(l.ink).child(p.name.clone())).child(div().text_color(l.soft).child(told(p.part)))
    }));
    let words = parts.iter().map(|p| format!("{} {}", p.name, told(p.part))).collect::<Vec<_>>().join(", ");
    let foot = div().id("languages").flex_none().px(px(16.0)).pt(px(8.0)).pb(px(12.0)).flex().flex_col().gap(px(4.0)).border_t_1().border_color(l.ink.opacity(0.08))
        .text_size(px(11.0)).line_height(px(16.0)).aria_label(words).child(line).child(names);
    Some(if cx.reduce_motion() { foot.into_any_element() } else { foot.with_animation("languages-in", Animation::new(std::time::Duration::from_millis(180)).with_easing(crate::feel::ease_out), |d, t| d.opacity(t)).into_any_element() })
}

#[cfg(test)]
mod tests {
    // Not all of it: `gpui` has a `test` of its own.
    use super::{Look, Share, ink, parts, told};
    fn shares(all: &[f32]) -> Vec<Share> { all.iter().map(|part| Share { name: "x", color: 0x012456, part: *part }).collect() }
    #[test]
    fn what_is_hardly_there_goes_together() {
        let l = Look::new(true);
        let seen = |all: &[f32]| parts(&shares(all), &l).iter().map(|p| told(p.part)).collect::<Vec<_>>();
        assert_eq!(seen(&[1.0]), ["100 %"]);
        assert_eq!(seen(&[0.995, 0.005]), ["100 %", "<1 %"]);
        assert_eq!(seen(&[0.98, 0.012, 0.005, 0.003]), ["98 %", "1 %", "<1 %"]);
        assert_eq!(seen(&[0.3, 0.2, 0.15, 0.1, 0.1, 0.1, 0.05]), ["30 %", "20 %", "15 %", "10 %", "10 %", "15 %"]);
        // The darkest of them is seen on the dark ground.
        assert!(ink(0x012456, true).l > 0.4 && ink(0xf1e05a, false).l < 0.65);
    }
}
