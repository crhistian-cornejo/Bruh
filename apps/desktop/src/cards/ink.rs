//! What charts and diagrams are drawn with. The same strokes go to the window or to a page of SVG, so the picture that is saved
//! is the one that was seen.
use super::chart;
use gpui::*;
use std::fmt::Write;

pub type Dot = (f32, f32);
#[derive(Clone, Copy)]
enum Step { Move(Dot), Line(Dot), Quad(Dot, Dot), Cubic(Dot, Dot, Dot), Close }
/// A path that either side can draw.
#[derive(Default)]
pub struct Path(Vec<Step>);
impl Path {
    pub fn go(&mut self, to: Dot) -> &mut Self { self.0.push(Step::Move(to)); self }
    pub fn line(&mut self, to: Dot) -> &mut Self { self.0.push(Step::Line(to)); self }
    pub fn bend(&mut self, to: Dot, by: Dot) -> &mut Self { self.0.push(Step::Quad(to, by)); self }
    pub fn close(&mut self) -> &mut Self { self.0.push(Step::Close); self }
    /// Along the points, from where it is.
    pub fn follow(&mut self, points: &[Dot], kind: &str) -> &mut Self {
        match kind {
            "linear" => for &p in points.iter().skip(1) { self.line(p); },
            "step" => for w in points.windows(2) { let mid = (w[0].0 + w[1].0) / 2.0; self.line((mid, w[0].1)).line((mid, w[1].1)).line(w[1]); },
            _ => for (i, (a, b)) in chart::bends(points, kind == "natural").into_iter().enumerate() { self.0.push(Step::Cubic(points[i + 1], a, b)); },
        }
        self
    }
    /// The same for points told from right to left, with their distances already turned round.
    pub fn back(&mut self, turned: &[Dot], kind: &str) -> &mut Self {
        let from = self.0.len();
        self.follow(turned, kind);
        let flip = |p: Dot| (-p.0, p.1);
        for s in &mut self.0[from..] { *s = match *s { Step::Line(p) => Step::Line(flip(p)), Step::Cubic(p, a, b) => Step::Cubic(flip(p), flip(a), flip(b)), s => s } }
        self
    }
    /// Smooth through its points, going on in the way the whole of it goes (down or across), so that it leaves and arrives straight.
    pub fn arc_through(&mut self, points: &[Dot]) -> &mut Self {
        let (Some(a), Some(z)) = (points.first(), points.last()) else { return self };
        let down = (z.1 - a.1).abs() >= (z.0 - a.0).abs() * 0.35 && points.windows(2).all(|w| (w[1].1 - w[0].1) * (z.1 - a.1) > 0.0);
        for w in points.windows(2) {
            let (p, q) = (w[0], w[1]);
            let (a, b) = if down { let m = (q.1 - p.1) / 2.0; ((p.0, p.1 + m), (q.0, q.1 - m)) } else { let m = (q.0 - p.0) / 2.0; ((p.0 + m, p.1), (q.0 - m, q.1)) };
            self.0.push(Step::Cubic(q, a, b));
        }
        self
    }
    /// Where it looks from its start and from where it comes into its end.
    pub fn ends(&self) -> Option<(Dot, Dot)> {
        let near = |s: &Step| match *s { Step::Cubic(_, a, _) => Some(a), Step::Line(p) => Some(p), _ => None };
        let last = |s: &Step| match *s { Step::Cubic(_, _, b) => Some(b), _ => None };
        Some((near(self.0.get(1)?)?, last(self.0.last()?)?))
    }
    fn trace(&self, mut to: PathBuilder) -> Option<gpui::Path> {
        let at = |p: Dot| point(px(p.0), px(p.1));
        for s in &self.0 { match *s { Step::Move(p) => to.move_to(at(p)), Step::Line(p) => to.line_to(at(p)), Step::Quad(p, c) => to.curve_to(at(p), at(c)), Step::Cubic(p, a, b) => to.cubic_bezier_to(at(p), at(a), at(b)), Step::Close => to.close() } }
        to.build().ok()
    }
    fn words(&self) -> String {
        let mut d = String::new();
        for s in &self.0 { let _ = match s {
            Step::Move(p) => write!(d, "M{} {}", p.0, p.1), Step::Line(p) => write!(d, "L{} {}", p.0, p.1), Step::Quad(p, c) => write!(d, "Q{} {} {} {}", c.0, c.1, p.0, p.1),
            Step::Cubic(p, a, b) => write!(d, "C{} {} {} {} {} {}", a.0, a.1, b.0, b.1, p.0, p.1), Step::Close => write!(d, "Z"),
        }; }
        d
    }
}

/// A page of its own, from its top left corner.
#[derive(Default)]
pub struct Page { body: String, fades: usize }
pub enum Sheet<'a> { Window(&'a mut Window, &'a mut App), Page(&'a mut Page) }

fn hex(c: Hsla) -> (String, f32) { let c = Rgba::from(c); let n = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8; (format!("#{:02x}{:02x}{:02x}", n(c.r), n(c.g), n(c.b)), c.a) }
fn safe(text: &str) -> String { text.chars().filter(|c| !c.is_control()).collect::<String>().replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;") }

impl Sheet<'_> {
    /// Words at a point: `side` is 0 for their left there, 0.5 for their middle and 1 for their right.
    pub fn write(&mut self, text: &str, at: Dot, side: f32, size: f32, weight: FontWeight, ink: Hsla) {
        match self {
            Sheet::Window(window, cx) => chart::write(text, point(px(at.0), px(at.1)), side, size, weight, ink, window, cx),
            Sheet::Page(page) => {
                let (color, alpha) = hex(ink);
                let anchor = if side < 0.25 { "start" } else if side > 0.75 { "end" } else { "middle" };
                // The window measures from the top of the line; SVG, from where the letters stand.
                let _ = write!(page.body, r#"<text x="{}" y="{}" font-size="{size}" font-weight="{}" text-anchor="{anchor}" fill="{color}" fill-opacity="{alpha}">{}</text>"#, at.0, at.1 + (size + 3.0) / 2.0 + size * 0.36, weight.0, safe(text));
            }
        }
    }
    pub fn stroke(&mut self, path: &Path, width: f32, ink: Hsla, dash: Option<f32>) {
        match self {
            Sheet::Window(window, _) => {
                let mut pen = PathBuilder::stroke(px(width));
                if let Some(d) = dash { pen = pen.dash_array(&[px(d), px(d)]); }
                if let Some(path) = path.trace(pen) { window.paint_path(path, ink); }
            }
            Sheet::Page(page) => {
                let (color, alpha) = hex(ink);
                let dash = dash.map(|d| format!(r#" stroke-dasharray="{d} {d}""#)).unwrap_or_default();
                let _ = write!(page.body, r#"<path d="{}" fill="none" stroke="{color}" stroke-opacity="{alpha}" stroke-width="{width}" stroke-linejoin="round"{dash}/>"#, path.words());
            }
        }
    }
    /// A straight hairline.
    pub fn rule(&mut self, a: Dot, b: Dot, width: f32, ink: Hsla, dash: Option<f32>) { let mut p = Path::default(); p.go(a).line(b); self.stroke(&p, width, ink, dash); }
    /// Filled from one ink at its top to another at its foot.
    pub fn fill(&mut self, path: &Path, top: Hsla, foot: Hsla) {
        match self {
            Sheet::Window(window, _) => if let Some(path) = path.trace(PathBuilder::fill()) { window.paint_path(path, linear_gradient(180.0, linear_color_stop(top, 0.0), linear_color_stop(foot, 1.0))) },
            Sheet::Page(page) => {
                let ((a, x), (b, y)) = (hex(top), hex(foot));
                page.fades += 1;
                let id = page.fades;
                let _ = write!(page.body, r#"<linearGradient id="f{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{a}" stop-opacity="{x}"/><stop offset="1" stop-color="{b}" stop-opacity="{y}"/></linearGradient><path d="{}" fill="url(#f{id})"/>"#, path.words());
            }
        }
    }
    /// Many little squares, each at its top left corner. In the window they go in one layer: none lies over another, and sorting
    /// thousands of them one by one is what would cost.
    pub fn dots(&mut self, all: impl Iterator<Item = (Dot, Hsla)>, side: f32) {
        match self {
            Sheet::Window(window, _) => window.paint_layer(|window| for (at, ink) in all { window.paint_quad(gpui::fill(Bounds::new(point(px(at.0), px(at.1)), size(px(side), px(side))), ink)); }),
            Sheet::Page(page) => {
                // One path for each ink: a tag for each square would make a page of megabytes.
                let mut inks: Vec<(Hsla, String)> = vec![];
                for (at, ink) in all {
                    let n = inks.iter().position(|i| i.0 == ink).unwrap_or_else(|| { inks.push((ink, String::new())); inks.len() - 1 });
                    let _ = write!(inks[n].1, "M{} {}h{side}v{side}h-{side}z", at.0, at.1);
                }
                for (ink, d) in inks { let (color, alpha) = hex(ink); let _ = write!(page.body, r#"<path d="{d}" fill="{color}" fill-opacity="{alpha}"/>"#); }
            }
        }
    }
    /// A box with each corner as round as it is told, from the top left and clockwise.
    pub fn slab(&mut self, area: Bounds<Pixels>, corners: [f32; 4], ink: Hsla, edge: Option<(f32, Hsla)>) {
        let (x, y, w, h) = (f32::from(area.origin.x), f32::from(area.origin.y), f32::from(area.size.width), f32::from(area.size.height));
        if w <= 0.0 || h <= 0.0 { return; }
        let most = w.min(h) / 2.0;
        let c = corners.map(|c| c.min(most).max(0.0));
        match self {
            Sheet::Window(window, _) => {
                let mut quad = gpui::fill(area, ink).corner_radii(Corners { top_left: px(c[0]), top_right: px(c[1]), bottom_right: px(c[2]), bottom_left: px(c[3]) });
                if let Some((w, ink)) = edge { quad = quad.border_widths(px(w)).border_color(ink); }
                window.paint_quad(quad);
            }
            Sheet::Page(page) => {
                let mut p = Path::default();
                p.go((x + c[0], y)).line((x + w - c[1], y)).bend((x + w, y + c[1]), (x + w, y)).line((x + w, y + h - c[2])).bend((x + w - c[2], y + h), (x + w, y + h)).line((x + c[3], y + h)).bend((x, y + h - c[3]), (x, y + h)).line((x, y + c[0])).bend((x + c[0], y), (x, y)).close();
                let (color, alpha) = hex(ink);
                let edge = edge.map(|(w, ink)| { let (c, a) = hex(ink); format!(r#" stroke="{c}" stroke-opacity="{a}" stroke-width="{w}""#) }).unwrap_or_default();
                let _ = write!(page.body, r#"<path d="{}" fill="{color}" fill-opacity="{alpha}"{edge}/>"#, p.words());
            }
        }
    }
    pub fn disc(&mut self, center: Dot, radius: f32, ink: Hsla, ring: Option<(f32, Hsla)>) {
        self.slab(Bounds::new(point(px(center.0 - radius), px(center.1 - radius)), size(px(radius * 2.0), px(radius * 2.0))), [radius; 4], ink, ring)
    }
}

/// The page as a PNG, at twice its size, on the paper of the window.
pub fn picture(page: &Page, wide: f32, high: f32, paper: Hsla) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{wide}" height="{high}" font-family="{FONT}"><rect width="100%" height="100%" fill="{}"/>{}</svg>"#, hex(paper).0, page.body);
    let mut options = usvg::Options::default();
    let fonts = options.fontdb_mut();
    // Only the ones that are written with: reading all of a computer takes seconds.
    for file in ["/System/Library/Fonts/HelveticaNeue.ttc", "C:\\Windows\\Fonts\\segoeui.ttf", "C:\\Windows\\Fonts\\seguisb.ttf", "C:\\Windows\\Fonts\\segoeuib.ttf"] { let _ = fonts.load_font_file(file); }
    // Other scripts are in fonts that each system names its own way.
    if fonts.is_empty() || page.body.chars().any(|c| c as u32 >= 0x0370 && !(0x2000..0x2300).contains(&(c as u32))) { fonts.load_system_fonts(); }
    // What the family names may be missing in a computer: anything there is reads better than nothing.
    options.fontdb_mut().set_sans_serif_family(if cfg!(target_os = "macos") { "Helvetica Neue" } else { "Segoe UI" });
    let tree = usvg::Tree::from_str(&svg, &options).ok()?;
    let mut pixels = tiny_skia::Pixmap::new((wide * 2.0).ceil() as u32, (high * 2.0).ceil() as u32)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(2.0, 2.0), &mut pixels.as_mut());
    pixels.encode_png().ok()
}
/// Families with a real cut of each weight: the variable one of the system would come out all the same.
const FONT: &str = "Helvetica Neue, Segoe UI, sans-serif";

#[cfg(test)]
mod tests {
    // By name: with everything of gpui its own `test` would hide the usual one.
    use super::{FontWeight, Page, Path, Sheet, black, picture, red, white};
    #[test]
    fn a_page_becomes_a_picture_and_no_words_break_it() {
        let mut page = Page::default();
        let mut sheet = Sheet::Page(&mut page);
        sheet.write("a < b & \"c\"", (10.0, 10.0), 0.0, 12.0, FontWeight::SEMIBOLD, black());
        sheet.disc((20.0, 40.0), 5.0, red(), Some((2.0, white())));
        let mut p = Path::default();
        p.go((0.0, 50.0)).follow(&[(0.0, 50.0), (20.0, 30.0), (40.0, 50.0)], "").close();
        sheet.fill(&p, red(), red().opacity(0.1));
        let png = picture(&page, 100.0, 60.0, white()).unwrap();
        let made = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(made.dimensions(), (200, 120));
        assert!(made.pixels().any(|p| p.0[0] > 200 && p.0[1] < 80) && made.enumerate_pixels().any(|(_, y, p)| y < 50 && p.0[0] < 90));
    }
}
