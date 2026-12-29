//! A formula set by RaTeX, kept as a drawing of outlines that is later inked in the colour of the words.
use gpui::SharedString;
use ratex_layout::{LayoutOptions, layout, to_display_list, validate_layout};
use ratex_svg::{SvgOptions, render_to_svg};
use ratex_types::{color::Color, display_item::DisplayItem, math_style::MathStyle};
use std::{collections::HashMap, hash::{DefaultHasher, Hash, Hasher}, sync::{Arc, LazyLock, Mutex}};

/// The air kept around the drawing, in ems, so a slanted letter is not cut.
pub const ROOM: f32 = 0.12;
/// What is longer than this is not a formula one reads.
const LONGEST: usize = 4_000;
/// Units of the drawing for each em.
const EM: f64 = 100.0;

/// Its sizes are in ems: from its left to its right, above its baseline and under it.
pub struct Formula { pub key: SharedString, pub svg: Vec<u8>, pub width: f32, pub height: f32, pub depth: f32 }

type Kept = HashMap<(String, bool), Option<Arc<Formula>>>;
static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);

/// Sets it once. `None` when it cannot be read: then it is shown as it was written.
pub fn set(tex: &str, display: bool) -> Option<Arc<Formula>> {
    let key = (tex.to_owned(), display);
    if let Some(known) = KEPT.lock().ok()?.get(&key) { return known.clone(); }
    // What a model writes must never close the program.
    let made = std::panic::catch_unwind(|| make(tex, display)).ok().flatten().map(Arc::new);
    let mut kept = KEPT.lock().ok()?;
    if kept.len() > 800 { kept.clear(); }
    kept.insert(key, made.clone());
    made
}

fn make(tex: &str, display: bool) -> Option<Formula> {
    if tex.len() > LONGEST || tex.trim().is_empty() { return None; }
    let nodes = ratex_parser::parse(tex).ok()?;
    let style = if display { MathStyle::Display } else { MathStyle::Text };
    let tree = layout(&nodes, &LayoutOptions { style, ..LayoutOptions::default() });
    validate_layout(&tree).ok()?;
    let mut list = to_display_list(&tree);
    // It is inked in one colour: a painted ground would be a blot over its own letters.
    list.items.retain(|item| !matches!(item, DisplayItem::Rect { color, .. } if *color != Color::BLACK));
    let (width, height, depth) = (list.width as f32, list.height as f32, list.depth as f32);
    if list.items.is_empty() || !(width > 0.0 && width < 400.0 && height + depth < 200.0) { return None; }
    let svg = render_to_svg(&list, &SvgOptions { font_size: EM, padding: ROOM as f64 * EM, stroke_width: 4.0, embed_glyphs: true, font_dir: String::new() });
    let mut print = DefaultHasher::new();
    (tex, display).hash(&mut print);
    Some(Formula { key: format!("math/{:016x}.svg", print.finish()).into(), svg: svg.into_bytes(), width, height, depth })
}

/// Too long or too high to sit inside a sentence.
pub fn tall(tex: &str) -> bool { set(tex, false).is_some_and(|f| f.width > 19.0 || f.height + f.depth > 2.6) }

#[cfg(test)]
mod tests {
    use super::set;
    #[test]
    fn formulas_are_set_as_outlines() {
        for tex in ["x", "E = mc^2", "\\frac{-b \\pm \\sqrt{b^2-4ac}}{2a}", "\\sum_{i=1}^{n} i = \\frac{n(n+1)}{2}", "\\int_0^\\infty e^{-x^2}\\,dx", "\\begin{pmatrix} a & b \\\\ c & d \\end{pmatrix}",
            "\\begin{align*}\na &= b \\\\\nc &= d\n\\end{align*}", "\\begin{aligned} f(x) &= x^2 \\end{aligned}", "\\begin{cases} 1 & x>0 \\\\ 0 & \\text{si no} \\end{cases}", "\\text{área} = \\pi r^2", "\\mathbb{R}^n \\to \\mathcal{L}", "\\ce{H2O}"] {
            let made = set(tex, true).unwrap_or_else(|| panic!("{tex}"));
            let svg = String::from_utf8_lossy(&made.svg);
            assert!(made.width > 0.0 && made.height > 0.0 && !svg.contains("<text"), "{tex}");
        }
    }
    #[test]
    fn what_cannot_be_read_is_left_alone() {
        for tex in ["\\frac{a", "\\nosuchthing{x}", "a^", "", "}{"] { assert!(set(tex, true).is_none(), "{tex}"); }
        assert!(set(&"x+".repeat(3_000), false).is_none());
    }
}
