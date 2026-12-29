//! Bruh dancing: the wave of what he hears and its words.
use super::now::Now;
use crate::{feel, look::glyph};
use bruh_system::{music::Pair, rhythm::{Kind, Rhythm, Section}};
use gpui::{prelude::*, *};
use std::time::Instant;

/// The names of the parts of a song, as the Mac says them.
pub fn part(section: Section) -> &'static str {
    // «Intro» is also a key of the keyboard and «Pausa» a button, so those parts of a song go by other keys.
    match section { Section::Quiet => t!("En pausa"), Section::Intro => if bruh_lang::now() == bruh_lang::Lang::Es { "Intro" } else { t!("Introducción") }, Section::Verse => t!("Verso"), Section::Build => t!("Subida"), Section::Drop => "Drop", Section::BreakDown => if bruh_lang::now() == bruh_lang::Lang::Es { "Pausa" } else { t!("Interludio") }, Section::Groove => t!("Ritmo"), Section::Instrumental => t!("Instrumental") }
}
fn heard(sound: &Rhythm, previewing: bool, source: Option<&str>) -> String {
    let from = match (previewing, source) { (true, _) => t!("Prueba · ").into(), (false, Some("Music")) => "Apple Music · ".into(), (false, Some(s)) => format!("{s} · "), _ => String::new() };
    from + if sound.kind == Kind::Music { part(sound.section) } else { sound.kind.title() }
}

/// The wave: what he hears, in the colours of the cover.
pub fn wave(now: &Now) -> Div {
    let sound = now.sound.clone();
    let tones = now.has_cover().then_some(now.tones);
    let colors: Vec<Hsla> = match tones {
        Some(t) => t.gradient().map(|c| super::art::color(c, 1.0)).to_vec(),
        None => [0x32ade6, 0x5856d6, 0xff2d55, 0xff9500, 0xffcc00].map(|c| Hsla::from(rgb(c))).to_vec(),
    };
    // The light of the cover is added to the two ends of the night behind.
    let tint = tones.map(|t: Pair| t.gradient()[0]);
    let night = |r: f32, g: f32, b: f32| -> Hsla { let (x, y, z) = tint.map_or((0.0, 0.0, 0.0), |t| (t.r as f32 * 0.22, t.g as f32 * 0.22, t.b as f32 * 0.22)); Rgba { r: (r + x).min(1.0), g: (g + y).min(1.0), b: (b + z).min(1.0), a: 1.0 }.into() };
    let words = div().flex().items_center().gap(px(6.0)).text_size(px(11.0)).line_height(px(14.0)).font_weight(FontWeight::MEDIUM).text_color(white().opacity(0.85))
        .child(heard(&sound, now.previewing, now.source.as_deref()))
        .children((sound.peak > 0.8).then(|| glyph("zap", 14.0, white())))
        .child(div().flex_1())
        .child(sound.bpm().map_or("— BPM".into(), |b| format!("≈ {b} BPM")));
    let line = canvas(|_, _, _| {}, move |b, _, window, _| {
        let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
        let at = |i: usize| point(b.origin.x + px(i as f32 / 63.0 * w), b.origin.y + px(h * (0.5 - sound.trace(i) * 0.48)));
        let ink = |part: f32| -> Hsla {
            let place = part.clamp(0.0, 1.0) * (colors.len() - 1) as f32;
            let i = (place as usize).min(colors.len() - 2);
            feel::tint(colors[i], colors[i + 1], place - i as f32)
        };
        // A soft glow under the line, and the line over it.
        for (width, alpha) in [(11.0, 0.10), (7.0, 0.18), (4.5, 0.25), (2.0, 1.0)] {
            for i in 0..63 {
                let mut p = PathBuilder::stroke(px(width));
                p.move_to(at(i));
                p.line_to(at(i + 1));
                if let Ok(p) = p.build() { window.paint_path(p, ink((i as f32 + 0.5) / 63.0).opacity(alpha)); }
                if alpha == 1.0 { window.paint_quad(fill(Bounds::centered_at(at(i + 1), size(px(width), px(width))), ink((i + 1) as f32 / 63.0)).corner_radii(px(width / 2.0))); }
            }
        }
    }).w_full().h(px(37.0));
    div().w_full().flex().flex_col().gap(px(3.0)).px(px(12.0)).py(px(7.0)).rounded(px(12.0))
        .bg(linear_gradient(90.0, linear_color_stop(night(0.08, 0.09, 0.19), 0.0), linear_color_stop(night(0.17, 0.08, 0.18), 1.0)))
        .child(words).child(line)
}

// MARK: What he says

/// Keeps the time of the preview honest.
pub fn previewing(until: Option<Instant>) -> bool { until.is_some_and(|t| Instant::now() < t) }

#[cfg(test)]
mod tests {
    use super::{heard, part};
    use bruh_system::rhythm::{Kind, Rhythm, Section};
    #[test]
    fn what_he_hears_is_said_as_on_the_mac() {
        let mut sound = Rhythm::default();
        assert_eq!(heard(&sound, false, None), "En pausa");
        (sound.kind, sound.section) = (Kind::Music, Section::Build);
        assert_eq!(heard(&sound, true, Some("Spotify")), "Prueba · Subida");
        assert_eq!(heard(&sound, false, Some("Music")), "Apple Music · Subida");
        assert_eq!(part(Section::BreakDown), "Pausa");
    }
}
