//! The line of a song on Bruh's chest: typeset away from the window into a picture of ink (BruhScene.swift).
use bruh_figure::Sheet;
use resvg::{tiny_skia, usvg};
use std::sync::{Arc, LazyLock};

const WIDE: u32 = 512;
const TALL: u32 = 96;

static FONT: LazyLock<Option<(Arc<usvg::fontdb::Database>, String)>> = LazyLock::new(|| {
    // Only the one font: reading them all takes seconds.
    #[cfg(target_os = "macos")]
    let files = ["/System/Library/Fonts/SFNSRounded.ttf", "/System/Library/Fonts/SFNS.ttf", "/System/Library/Fonts/Helvetica.ttc"];
    #[cfg(windows)]
    let files = ["C:\\Windows\\Fonts\\segoeuib.ttf", "C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\arialbd.ttf"];
    #[cfg(not(any(target_os = "macos", windows)))]
    let files = ["/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf", "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf"];
    let mut db = usvg::fontdb::Database::new();
    if !files.iter().any(|f| db.load_font_file(f).is_ok()) { return None }
    let family = db.faces().next()?.families.first()?.0.clone();
    Some((Arc::new(db), family))
});

fn tree(text: &str, size: f32, x: f32, anchor: &str) -> Option<usvg::Tree> {
    let (db, family) = FONT.as_ref()?;
    let text = text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    let svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{WIDE}' height='{TALL}'><text x='{x}' y='{}' text-anchor='{anchor}' font-family=\"'{family}'\" font-size='{size}' font-weight='700' fill='white' xml:space='preserve'>{text}</text></svg>", TALL as f32 / 2.0 + size * 0.35);
    usvg::Tree::from_str(&svg, &usvg::Options { fontdb: db.clone(), ..usvg::Options::default() }).ok()
}
fn wide(text: &str, size: f32) -> f32 { if text.is_empty() { return 0.0 } tree(text, size, 0.0, "start").map_or(0.0, |t| t.root().abs_bounding_box().width()) }

/// The picture of the line, and where each of its words begins and ends, from 0 to 1 across it.
pub fn typeset(text: &str) -> Option<(Arc<Sheet>, Vec<(f32, f32)>)> {
    let mut size = 44.0;
    let mut total = wide(text, size);
    // As large as it fits.
    for _ in 0..3 {
        if total <= 496.0 { break }
        size = (size * 492.0 / total).max(12.0);
        total = wide(text, size);
    }
    let start = (WIDE as f32 - total) / 2.0;
    let picture = tree(text, size, WIDE as f32 / 2.0, "middle")?;
    let mut pixels = tiny_skia::Pixmap::new(WIDE, TALL)?;
    resvg::render(&picture, tiny_skia::Transform::identity(), &mut pixels.as_mut());
    let ink = pixels.data().chunks(4).map(|p| p[3]).collect();
    // A dot after the words keeps their trailing space in the measure.
    let dot = wide(".", size);
    let until = |to: usize| (wide(&format!("{}.", &text[..to]), size) - dot).max(0.0);
    let mut words = vec![];
    let mut at = 0;
    for word in text.split(' ') {
        let end = at + word.len();
        if !word.is_empty() { words.push((((start + until(at)) / WIDE as f32).clamp(0.0, 1.0), ((start + until(end)) / WIDE as f32).clamp(0.0, 1.0))); }
        at = end + 1;
    }
    Some((Arc::new(Sheet { width: WIDE, height: TALL, ink }), words))
}

#[cfg(test)]
mod tests {
    use super::typeset;
    #[test]
    fn the_line_is_written_in_order_and_fits() {
        let Some((sheet, words)) = typeset("Luz de neón sobre tu cara bailando sin mirar atrás") else { return };
        assert_eq!((sheet.ink.len(), words.len()), (512 * 96, 10));
        assert!(sheet.ink.iter().any(|a| *a > 200));
        assert!(words.windows(2).all(|w| w[0].1 <= w[1].0 + 0.01) && words[0].0 >= 0.0 && words[9].1 <= 1.0);
    }
}
