//! The materials a design is made with and that nobody should write by hand: meshes of colour, grain, patterns and curves. They are
//! drawn here as vectors, so they are sharp at any size, weigh little and are the same each time for the same seed.
use std::{collections::HashMap, fmt::Write as _};

/// What can be drawn. The first ones repeat; the others cover the whole of where they are put.
pub const TILES: [&str; 10] = ["dots", "grid", "lines", "crosses", "waves", "checks", "hexagons", "triangles", "scales", "grain"];
pub const FULL: [&str; 9] = ["mesh", "aurora", "topography", "halftone", "rays", "rings", "blob", "dunes", "constellation"];

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Art {
    pub kind: String,
    /// The colours, as CSS writes them. The first one is the line of a pattern.
    pub colours: Vec<String>,
    /// What is behind. Without it, whatever is there is seen through.
    pub ground: Option<String>,
    /// How big what is repeated is, in points, and how thick its line.
    pub size: f64, pub weight: f64,
    pub angle: f64,
    /// How much grain is over it, from 0 to 1.
    pub grain: f64,
    pub seed: u64,
    pub wide: f64, pub tall: f64,
}
impl Default for Art {
    fn default() -> Art { Art { kind: "mesh".into(), colours: vec![], ground: None, size: 0.0, weight: 0.0, angle: 0.0, grain: 0.0, seed: 1, wide: 1600.0, tall: 1000.0 } }
}

const MADE: &str = "bruh ";
/// How a drawing of here was made. `None` for any other.
pub fn made(svg: &str) -> Option<Art> { serde_json::from_str(svg.split_once(&format!("<!--{MADE}"))?.1.split_once("-->")?.0).ok() }

/// The same numbers for the same seed.
struct Dice(u64);
impl Dice {
    fn new(seed: u64) -> Dice { Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x1234_5678_9abc_def1) }
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }
    fn between(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.next() }
}
/// A number as short as it is seen.
fn n(v: f64) -> String { let v = (v * 10.0).round() / 10.0; if v == 0.0 { "0".into() } else { format!("{v}") } }

/// A colour of CSS and nothing else: it goes inside of an attribute.
pub fn colour(said: &str) -> Option<String> {
    let c = said.trim();
    let hex = c.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 4 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()));
    let made = ["rgb(", "rgba(", "hsl(", "hsla("].iter().any(|k| c.starts_with(k)) && c.ends_with(')') && c.len() < 60 && c.chars().all(|c| c.is_ascii_alphanumeric() || "(),.% /-".contains(c));
    let word = (3..=20).contains(&c.len()) && c.chars().all(|c| c.is_ascii_alphabetic());
    (hex || made || word).then(|| c.to_owned())
}

/// Hills with no corners, from -1 to 1: a few long waves in directions of their own.
struct Field([(f64, f64, f64); 6]);
impl Field {
    fn new(d: &mut Dice, long: f64) -> Field { Field(std::array::from_fn(|i| { let (a, k) = ((i as f64 + d.between(0.1, 0.9)) * std::f64::consts::PI / 6.0, std::f64::consts::TAU / (long * d.between(0.6, 1.7))); (a.cos() * k, a.sin() * k, d.between(0.0, std::f64::consts::TAU)) })) }
    fn at(&self, x: f64, y: f64) -> f64 { self.0.iter().map(|(a, b, c)| (a * x + b * y + c).sin()).sum::<f64>() / 3.2 }
}

impl Art {
    /// Whether it is repeated instead of covering everything.
    pub fn repeats(&self) -> bool { TILES.contains(&self.kind.as_str()) }
    fn ink(&self, i: usize) -> &str { if self.colours.is_empty() { "#8a8178" } else { &self.colours[i % self.colours.len()] } }
    fn size_or(&self, usual: f64) -> f64 { if self.size > 0.0 { self.size.clamp(4.0, 600.0) } else { usual } }
    fn weight_or(&self, usual: f64) -> f64 { if self.weight > 0.0 { self.weight.clamp(0.25, 60.0) } else { usual } }

    /// How CSS puts it: what goes in `background`.
    pub fn css(&self, address: &str) -> String {
        if !self.repeats() { return format!("url(\"{address}\") center / cover no-repeat"); }
        let (w, h) = self.tile();
        format!("url(\"{address}\") 0 0 / {}px {}px", n(w), n(h))
    }
    /// A small one to choose it by: what repeats, repeated.
    pub fn thumb(&self, w: f64, h: f64) -> Option<String> {
        if !self.repeats() || self.kind == "grain" { return Art { wide: w * 4.0, tall: h * 4.0, size: if self.repeats() { 0.0 } else { match self.kind.as_str() { "topography" => w * 1.7, "halftone" => w / 4.0, "rings" => w / 3.0, "constellation" => w, _ => self.size } }, weight: 3.0, grain: if self.repeats() { 1.0 } else { 0.0 }, ..self.clone() }.drawn(); }
        let small = Art { size: match self.kind.as_str() { "waves" | "scales" | "triangles" => 14.0, "hexagons" => 6.0, "lines" | "checks" => 6.0, _ => 9.0 }, ground: None, ..self.clone() };
        let ((tw, th), one) = (small.tile(), small.drawn()?);
        let inside = &one[one.find('>')? + 1..one.rfind("</svg>")?];
        let ground = self.ground.as_deref().map(|c| format!("<rect width=\"{w}\" height=\"{h}\" fill=\"{c}\"/>")).unwrap_or_default();
        Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><defs><pattern id=\"t\" width=\"{tw}\" height=\"{th}\" patternUnits=\"userSpaceOnUse\">{inside}</pattern></defs>{ground}<rect width=\"{w}\" height=\"{h}\" fill=\"url(#t)\"/></svg>"))
    }
    /// The box that repeats.
    fn tile(&self) -> (f64, f64) {
        let s = self.size_or(match self.kind.as_str() { "grain" => 240.0, "waves" => 48.0, "hexagons" => 28.0, "scales" => 40.0, "lines" => 14.0, "triangles" => 36.0, _ => 24.0 });
        match self.kind.as_str() { "waves" => (s, (s * 0.5).round()), "hexagons" => (s * 3.0, (s * 3.0f64.sqrt() * 100.0).round() / 100.0), "scales" => (s, s / 2.0), "triangles" => (s, (s * 0.866 * 200.0).round() / 100.0), "checks" => (s * 2.0, s * 2.0), _ => (s, s) }
    }

    /// How it is put on an element, style by style.
    pub fn styles(&self, address: &str) -> Vec<(&'static str, String)> {
        let (w, h) = self.tile();
        let (size, repeat, place) = if self.repeats() { (format!("{}px {}px", n(w), n(h)), "repeat", "0 0") } else { ("cover".into(), "no-repeat", "center") };
        vec![("background-image", format!("url(\"{address}\")")), ("background-size", size), ("background-repeat", repeat.into()), ("background-position", place.into())]
    }
    /// The drawing, with how it was made written inside, so that it can be changed later.
    pub fn svg(&self) -> Option<String> {
        let drawn = self.drawn()?;
        let at = drawn.find('>')? + 1;
        Some(format!("{}<!--{MADE}{}-->{}", &drawn[..at], serde_json::to_string(self).ok()?.replace("--", "- -"), &drawn[at..]))
    }
    fn drawn(&self) -> Option<String> {
        if self.repeats() { return Some(self.pattern()); }
        let (w, h) = (self.wide.clamp(64.0, 4000.0).round(), self.tall.clamp(64.0, 4000.0).round());
        let mut d = Dice::new(self.seed);
        let mut defs = String::new();
        let inside = match self.kind.as_str() {
            "mesh" => self.mesh(w, h, &mut d, &mut defs),
            "aurora" => self.aurora(w, h, &mut d, &mut defs),
            "topography" => self.topography(w, h, &mut d),
            "halftone" => self.halftone(w, h, &mut d),
            "rays" => self.rays(w, h),
            "rings" => self.rings(w, h),
            "blob" => self.blob(w, h, &mut d, &mut defs),
            "dunes" => self.dunes(w, h, &mut d, &mut defs),
            "constellation" => self.constellation(w, h, &mut d),
            _ => return None,
        };
        let ground = self.ground.as_ref().map(|c| format!("<rect width=\"{w}\" height=\"{h}\" fill=\"{c}\"/>")).unwrap_or_default();
        let grain = if self.grain > 0.0 {
            defs += &grained("g", self.grain, self.seed);
            format!("<rect width=\"{w}\" height=\"{h}\" filter=\"url(#g)\" style=\"mix-blend-mode:overlay\"/>")
        } else { String::new() };
        let defs = if defs.is_empty() { defs } else { format!("<defs>{defs}</defs>") };
        Some(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\" preserveAspectRatio=\"xMidYMid slice\">{defs}{ground}{inside}{grain}</svg>"))
    }

    /// Soft lights of colour that melt into each other, with no edge anywhere.
    fn mesh(&self, w: f64, h: f64, d: &mut Dice, defs: &mut String) -> String {
        let big = w.max(h);
        let _ = write!(defs, "<filter id=\"b\" x=\"-60%\" y=\"-60%\" width=\"220%\" height=\"220%\"><feGaussianBlur stdDeviation=\"{}\"/></filter>", n(big * 0.085));
        let mut out = String::new();
        if self.ground.is_none() { let _ = write!(out, "<rect width=\"{w}\" height=\"{h}\" fill=\"{}\"/>", self.ink(0)); }
        out += "<g filter=\"url(#b)\">";
        // One in each part of the page, so that no colour is left without its place.
        let count = (self.colours.len() * 2).clamp(5, 12);
        for i in 0..count {
            let (col, row) = ((i % 3) as f64, (i / 3) as f64);
            let rows = (count as f64 / 3.0).ceil();
            let (x, y) = ((col + d.between(0.05, 0.95)) / 3.0 * w, (row + d.between(0.05, 0.95)) / rows * h);
            let (rx, ry) = (big * d.between(0.16, 0.34), big * d.between(0.12, 0.26));
            let _ = write!(out, "<ellipse cx=\"{}\" cy=\"{}\" rx=\"{}\" ry=\"{}\" transform=\"rotate({} {} {})\" fill=\"{}\"/>", n(x), n(y), n(rx), n(ry), n(d.between(-60.0, 60.0)), n(x), n(y), self.ink(i + 1));
        }
        out + "</g>"
    }
    /// Curtains of light over the ground.
    fn aurora(&self, w: f64, h: f64, d: &mut Dice, defs: &mut String) -> String {
        let _ = write!(defs, "<filter id=\"b\" x=\"-40%\" y=\"-60%\" width=\"180%\" height=\"220%\"><feGaussianBlur stdDeviation=\"{} {}\"/></filter>", n(w * 0.025), n(h * 0.07));
        let mut out = String::from("<g filter=\"url(#b)\">");
        for i in 0..self.colours.len().clamp(3, 7) {
            let (base, tall) = (h * d.between(0.22, 0.72), h * d.between(0.10, 0.24));
            let (a, b, c) = (h * d.between(-0.24, 0.24), h * d.between(-0.24, 0.24), h * d.between(-0.18, 0.18));
            let _ = write!(out, "<path d=\"M{} {}C{} {} {} {} {} {}L{} {}C{} {} {} {} {} {}Z\" fill=\"{}\" opacity=\"{}\"/>", n(-w * 0.1), n(base), n(w * 0.3), n(base + a), n(w * 0.65), n(base + b), n(w * 1.1), n(base + c),
                n(w * 1.1), n(base + c + tall), n(w * 0.65), n(base + b + tall * 1.5), n(w * 0.3), n(base + a + tall * 0.6), n(-w * 0.1), n(base + tall), self.ink(i), n(d.between(0.6, 0.95)));
        }
        out + "</g>"
    }
    /// The lines of equal height of a map.
    fn topography(&self, w: f64, h: f64, d: &mut Dice) -> String {
        let field = Field::new(d, self.size_or(760.0));
        let cell = (w.max(h) / 56.0).max(14.0);
        let (cols, rows) = ((w / cell).ceil() as usize + 1, (h / cell).ceil() as usize + 1);
        let high: Vec<Vec<f64>> = (0..=rows).map(|r| (0..=cols).map(|c| field.at(c as f64 * cell, r as f64 * cell)).collect()).collect();
        let mut out = format!("<g fill=\"none\" stroke-width=\"{}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">", n(self.weight_or(1.4)));
        for (i, level) in (0..13).map(|i| -1.2 + i as f64 * 0.2).enumerate() {
            let mut path = String::new();
            for line in contour(&high, level, cell) { smooth(&mut path, &line); }
            if !path.is_empty() { let _ = write!(out, "<path d=\"{path}\" stroke=\"{}\"/>", self.ink(i)); }
        }
        out + "</g>"
    }
    /// A light told only with the size of its dots.
    fn halftone(&self, w: f64, h: f64, d: &mut Dice) -> String {
        let step = self.size_or(26.0).max((w * h / 2600.0).sqrt());
        let (cx, cy, reach) = (w * d.between(0.25, 0.75), h * d.between(0.2, 0.8), w.max(h) * 0.72);
        let field = Field::new(d, w * 0.8);
        let mut out = format!("<g fill=\"{}\">", self.ink(0));
        let (mut row, mut y) = (0, 0.0);
        while y <= h + step {
            let mut x = if row % 2 == 0 { 0.0 } else { step / 2.0 };
            while x <= w + step {
                let light = (1.0 - ((x - cx).hypot(y - cy) / reach)).clamp(0.0, 1.0) * (0.86 + 0.24 * field.at(x, y));
                let r = step * 0.62 * light.clamp(0.0, 1.0);
                if r > step * 0.035 { let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>", n(x), n(y), n(r)); }
                x += step;
            }
            (row, y) = (row + 1, y + step * 0.866);
        }
        out + "</g>"
    }
    fn rays(&self, w: f64, h: f64) -> String {
        let (cx, cy, far) = (w / 2.0, h / 2.0, w.hypot(h));
        let count = (360.0 / self.size_or(12.0).clamp(4.0, 60.0)).round().max(3.0);
        let mut out = String::new();
        for i in 0..count as usize {
            let (a, b) = ((self.angle + i as f64 * 360.0 / count).to_radians(), (self.angle + (i as f64 + 0.5) * 360.0 / count).to_radians());
            let _ = write!(out, "<path d=\"M{} {}L{} {}L{} {}Z\" fill=\"{}\"/>", n(cx), n(cy), n(cx + a.cos() * far), n(cy + a.sin() * far), n(cx + b.cos() * far), n(cy + b.sin() * far), self.ink(i));
        }
        out
    }
    fn rings(&self, w: f64, h: f64) -> String {
        let (step, mut out) = (self.size_or(44.0), format!("<g fill=\"none\" stroke-width=\"{}\">", n(self.weight_or(1.5))));
        let (far, mut r, mut i) = (w.hypot(h) / 2.0, step, 0);
        while r < far && i < 220 { let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" stroke=\"{}\"/>", n(w / 2.0), n(h / 2.0), n(r), self.ink(i)); (r, i) = (r + step, i + 1); }
        out + "</g>"
    }
    /// A soft shape of its own, for a mask, a picture or what is behind something.
    fn blob(&self, w: f64, h: f64, d: &mut Dice, defs: &mut String) -> String {
        let _ = write!(defs, "<linearGradient id=\"f\" gradientTransform=\"rotate({} .5 .5)\">", n(self.angle));
        let count = self.colours.len().max(1);
        for i in 0..count { let _ = write!(defs, "<stop offset=\"{}\" stop-color=\"{}\"/>", if count == 1 { "0".into() } else { format!("{:.2}", i as f64 / (count - 1) as f64) }, self.ink(i)); }
        *defs += "</linearGradient>";
        let phases: [f64; 3] = std::array::from_fn(|_| d.between(0.0, std::f64::consts::TAU));
        let points: Vec<(f64, f64)> = (0..12).map(|i| {
            let a = i as f64 / 12.0 * std::f64::consts::TAU;
            let r = w.min(h) * 0.5 * (0.80 + 0.10 * (2.0 * a + phases[0]).sin() + 0.06 * (3.0 * a + phases[1]).sin() + 0.03 * (4.0 * a + phases[2]).sin());
            (w / 2.0 + a.cos() * r, h / 2.0 + a.sin() * r)
        }).collect();
        let mut path = String::new();
        smooth(&mut path, &[points.as_slice(), &points[..1]].concat());
        format!("<path d=\"{path}\" fill=\"url(#f)\"/>")
    }
    /// Hills one behind the other, the last one the nearest.
    fn dunes(&self, w: f64, h: f64, d: &mut Dice, defs: &mut String) -> String {
        let count = self.colours.len().clamp(3, 8);
        let mut out = String::new();
        for i in 0..count {
            let base = h * (0.30 + 0.62 * i as f64 / count as f64);
            let (lift, phase) = (h * d.between(0.05, 0.13), d.between(0.0, std::f64::consts::TAU));
            let top: Vec<(f64, f64)> = (0..=9).map(|k| { let x = k as f64 / 9.0; (x * w, base + lift * ((x * 5.2 + phase).sin() + 0.45 * (x * 9.7 + phase * 2.0).sin())) }).collect();
            let mut path = String::new();
            smooth(&mut path, &top);
            let _ = write!(defs, "<linearGradient id=\"d{i}\" x2=\"0\" y2=\"1\"><stop stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\" stop-opacity=\".82\"/></linearGradient>", self.ink(i), self.ink(i));
            let _ = write!(out, "<path d=\"{path}L{w} {h}L0 {h}Z\" fill=\"url(#d{i})\"/>");
        }
        out
    }
    /// Points and the ones that are near each other joined.
    fn constellation(&self, w: f64, h: f64, d: &mut Dice) -> String {
        let step = self.size_or(130.0).max((w * h / 260.0).sqrt());
        let mut points = vec![];
        for r in 0..(h / step).ceil() as usize { for c in 0..(w / step).ceil() as usize { points.push(((c as f64 + d.between(0.1, 0.9)) * step, (r as f64 + d.between(0.1, 0.9)) * step)); } }
        let mut out = format!("<g stroke=\"{}\" stroke-width=\"{}\" stroke-opacity=\".45\">", self.ink(0), n(self.weight_or(1.0)));
        for (i, a) in points.iter().enumerate() { for b in &points[i + 1..] { if (a.0 - b.0).hypot(a.1 - b.1) < step * 1.02 { let _ = write!(out, "<path d=\"M{} {}L{} {}\"/>", n(a.0), n(a.1), n(b.0), n(b.1)); } } }
        out += "</g>";
        for (i, p) in points.iter().enumerate() { let _ = write!(out, "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{}\"/>", n(p.0), n(p.1), n(d.between(1.6, 4.2)), self.ink(i)); }
        out
    }

    /// One box of what repeats, whose edges meet the ones of the next.
    fn pattern(&self) -> String {
        let (w, h) = self.tile();
        let (ink, line) = (self.ink(0), self.weight_or(1.0));
        let other = self.colours.get(1).map_or(ink, String::as_str);
        let stroke = |path: String| format!("<path d=\"{path}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"{}\"/>", n2(line));
        let (half, tall) = (w / 2.0, h / 2.0);
        let inside = match self.kind.as_str() {
            "dots" => format!("<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"{ink}\"/>", n2(half), n2(tall), n2(self.weight_or(1.5))),
            "grid" => stroke(format!("M0 {0}H{w}M{0} 0V{h}", n2(line / 2.0))),
            "crosses" => { let a = w * 0.13; stroke(format!("M{} {}h{}M{} {}v{}", n2(half - a), n2(tall), n2(a * 2.0), n2(half), n2(tall - a), n2(a * 2.0))) }
            "waves" => { let (m, a) = (n2(tall), h * 0.42); stroke(format!("M{} {m}Q{} {} 0 {m}T{} {m}T{} {m}T{} {m}", n2(-half), n2(-w * 0.25), n2(tall + a), n2(half), n2(w), n2(w * 1.5))) }
            "checks" => format!("<path d=\"M0 0h{half}v{tall}H0zM{half} {tall}h{half}v{tall}h-{half}z\" fill=\"{ink}\"/>"),
            // Two of them to each box, one of each colour, and the corners of the ones around.
            "hexagons" => { let s = w / 3.0; let one = stroke(format!("M0 {t}H{a}L{b} 0H{c}L{d} {t}H{w}M{a} {t}L{b} {h}H{c}L{d} {t}", t = n2(tall), a = n2(s * 0.5), b = n2(s), c = n2(s * 2.0), d = n2(s * 2.5))); format!("<g transform=\"translate(0 {})\">{one}</g><g transform=\"translate(0 {})\">{one}</g>", n2(h / 4.0), n2(-h * 0.75)) }
            "triangles" => format!("<path d=\"M0 {t}L{half} 0L{w} {t}Z\" fill=\"{ink}\"/><path d=\"M{} {h}L0 {t}L{half} {h}ZM{half} {h}L{w} {t}V{h}Z\" fill=\"{other}\" stroke=\"{other}\" stroke-width=\".4\"/>", n2(0.0), t = n2(tall)),
            "scales" => {
                // Each one without what the ones in front hide of it, and not painted over: what is behind is seen between the lines.
                let r = n2(half * 0.98);
                let hole = |x: f64, y: f64| format!("M{} {}a{r} {r} 0 1 0 {d} 0a{r} {r} 0 1 0 -{d} 0Z", n2(x - half * 0.98), n2(y), d = n2(half * 1.96));
                let whole = format!("M{0} {0}h{1}v{1}h-{1}Z", n2(-w * 2.0), n2(w * 4.0));
                let mut out = format!("<clipPath id=\"p\"><path clip-rule=\"evenodd\" d=\"{whole}{}{}\"/></clipPath><clipPath id=\"q\"><path clip-rule=\"evenodd\" d=\"{whole}{}\"/></clipPath>", hole(-half, tall), hole(half, tall), hole(0.0, h));
                for (x, y) in [(half, tall), (0.0, h), (w, h), (half, h + tall), (0.0, h * 2.0), (w, h * 2.0)] {
                    let rings = [0.98, 0.68, 0.38].iter().map(|k| format!("<circle r=\"{}\"/>", n2(half * k))).collect::<String>();
                    let _ = write!(out, "<g transform=\"translate({} {})\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"{}\"><g clip-path=\"url(#p)\"><g clip-path=\"url(#q)\">{rings}</g></g></g>", n2(x), n2(y), n2(line));
                }
                out
            }
            "grain" => "<rect width=\"100%\" height=\"100%\" filter=\"url(#g)\"/>".into(),
            // Lines at an angle: a pattern of its own inside, which is what knows how to meet its edges.
            _ => {
                let a = if self.angle == 0.0 { 45.0 } else { self.angle };
                return format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{t}\" height=\"{t}\" viewBox=\"0 0 {t} {t}\">{}{}</svg>", self.ground.as_ref().map(|c| format!("<rect width=\"100%\" height=\"100%\" fill=\"{c}\"/>")).unwrap_or_default(), slanted(a, w, line, ink), t = n2(w));
            }
        };
        let defs = if self.kind == "grain" { format!("<defs>{}</defs>", grained("g", if self.grain > 0.0 { self.grain } else { 0.5 }, self.seed)) } else { String::new() };
        let ground = self.ground.as_ref().map(|c| format!("<rect width=\"100%\" height=\"100%\" fill=\"{c}\"/>")).unwrap_or_default();
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{0}\" height=\"{1}\" viewBox=\"0 0 {0} {1}\">{defs}{ground}{inside}</svg>", n2(w), n2(h))
    }
}
/// With one more digit, for what is as small as a box that repeats.
fn n2(v: f64) -> String { let v = (v * 100.0).round() / 100.0; if v == 0.0 { "0".into() } else { format!("{v}") } }
/// Only four slants meet the box of the next one: the nearest is taken.
fn slanted(angle: f64, w: f64, line: f64, ink: &str) -> String {
    let near = ((angle.rem_euclid(180.0) / 45.0).round() as i32) % 4;
    let path = match near {
        0 => format!("M0 {0}H{1}", n2(w / 2.0), n2(w)),
        2 => format!("M{0} 0V{1}", n2(w / 2.0), n2(w)),
        // The two corners are of the ones of the boxes beside.
        1 => format!("M{a} {b}L{b} {a}M{a} {c}L{c} {a}M{e} {d}L{d} {e}", a = n2(-w * 0.25), b = n2(w * 0.25), c = n2(w * 1.25), d = n2(w * 1.25), e = n2(w * 0.75)),
        _ => format!("M{a} {e}L{b} {d}M{a} {a}L{d} {d}M{e} {a}L{d} {b}", a = n2(-w * 0.25), b = n2(w * 0.25), d = n2(w * 1.25), e = n2(w * 0.75)),
    };
    format!("<path d=\"{path}\" fill=\"none\" stroke=\"{ink}\" stroke-width=\"{}\"/>", n2(line))
}
/// The grain of a film: noise without colour, and only as much of it as is asked for.
fn grained(id: &str, much: f64, seed: u64) -> String {
    format!("<filter id=\"{id}\" x=\"0\" y=\"0\" width=\"100%\" height=\"100%\"><feTurbulence type=\"fractalNoise\" baseFrequency=\".82\" numOctaves=\"2\" seed=\"{}\" stitchTiles=\"stitch\"/><feColorMatrix values=\"0 0 0 0 .5  0 0 0 0 .5  0 0 0 0 .5  1.6 0 0 0 {}\"/><feComponentTransfer><feFuncA type=\"linear\" slope=\"{:.2}\"/></feComponentTransfer></filter>", seed % 997, "-.5", much.clamp(0.0, 1.0) * 0.9)
}

/// The lines where a field is that high, each one whole from its beginning to its end.
fn contour(high: &[Vec<f64>], level: f64, cell: f64) -> Vec<Vec<(f64, f64)>> {
    // Every side of a cell has a name of its own: the row, the column and whether it goes down.
    type Side = (usize, usize, bool);
    let mut joined: HashMap<Side, Vec<Side>> = HashMap::new();
    let mut order: Vec<Side> = vec![];
    let mut spots: HashMap<Side, (f64, f64)> = HashMap::new();
    for r in 0..high.len() - 1 { for c in 0..high[r].len() - 1 {
        let (a, b, e, f) = (high[r][c], high[r][c + 1], high[r + 1][c + 1], high[r + 1][c]);
        let sides: [(Side, f64, f64); 4] = [((r, c, false), a, b), ((r, c + 1, true), b, e), ((r + 1, c, false), f, e), ((r, c, true), a, f)];
        let cut: Vec<Side> = sides.iter().filter(|(_, p, q)| (*p < level) != (*q < level)).map(|(side, p, q)| {
            let k = (level - p) / (q - p);
            spots.entry(*side).or_insert(if side.2 { (side.1 as f64 * cell, (side.0 as f64 + k) * cell) } else { ((side.1 as f64 + k) * cell, side.0 as f64 * cell) });
            *side
        }).collect();
        for two in cut.chunks_exact(2) { for (x, y) in [(two[0], two[1]), (two[1], two[0])] { let all = joined.entry(x).or_default(); if all.is_empty() { order.push(x); } all.push(y); } }
    } }
    let mut lines = vec![];
    let mut done: std::collections::HashSet<Side> = Default::default();
    // The open ones first, from one of their ends; what is left goes round.
    let ends: Vec<Side> = order.iter().copied().filter(|s| joined[s].len() == 1).collect();
    for start in ends.into_iter().chain(order.iter().copied()) {
        if done.contains(&start) { continue; }
        let (mut line, mut at) = (vec![], start);
        loop {
            done.insert(at);
            line.push(spots[&at]);
            match joined[&at].iter().find(|s| !done.contains(s)) { Some(next) => at = *next, None => break }
        }
        if joined[&at].contains(&start) && line.len() > 2 { line.push(spots[&start]); }
        // Two crossings almost in the same place would be a corner in the curve.
        let end = line[line.len() - 1];
        let mut kept: Vec<(f64, f64)> = vec![];
        for p in line { if kept.last().is_none_or(|q| (p.0 - q.0).hypot(p.1 - q.1) > cell * 0.6) { kept.push(p); } }
        if kept.last() != Some(&end) { if kept.len() > 1 { kept.pop(); } kept.push(end); }
        if kept.len() > 3 { lines.push(kept); }
    }
    lines
}
/// A curve that goes through all of them with no corner. One that ends where it begins has none there either.
fn smooth(out: &mut String, p: &[(f64, f64)]) {
    if p.len() < 2 { return; }
    let (last, round) = (p.len() - 1, p.len() > 3 && p[0] == p[p.len() - 1]);
    let at = |i: isize| -> (f64, f64) { if round { p[i.rem_euclid(last as isize) as usize] } else { p[i.clamp(0, last as isize) as usize] } };
    let _ = write!(out, "M{} {}", n(p[0].0), n(p[0].1));
    for i in 0..last as isize {
        let (a, b, c, d) = (at(i - 1), at(i), at(i + 1), at(i + 2));
        let _ = write!(out, "C{} {} {} {} {} {}", n(b.0 + (c.0 - a.0) / 6.0), n(b.1 + (c.1 - a.1) / 6.0), n(c.0 - (d.0 - b.0) / 6.0), n(c.1 - (d.1 - b.1) / 6.0), n(c.0), n(c.1));
    }
    if round { out.push('Z'); }
}

/// A drawing written by a model, to be kept as a file: whole, with its size, and with nothing that runs or that looks outside.
pub fn vector(said: &str) -> Result<String, String> {
    let from = said.find("<svg").ok_or("svg tiene que ser un dibujo completo, de <svg> a </svg>.")?;
    let to = said.rfind("</svg>").filter(|t| *t > from).ok_or("Al dibujo le falta su </svg>.")?;
    let mut svg = said[from..to + 6].to_owned();
    if svg.len() > 400_000 { return Err("El dibujo es demasiado grande.".into()); }
    let low = svg.to_ascii_lowercase();
    if ["<script", "<foreignobject", "<image", "<!entity", "<iframe", "javascript:", "@import"].iter().any(|b| low.contains(b)) || regex::Regex::new(r#"\son[a-z]+\s*="#).unwrap().is_match(&low) { return Err("El dibujo no puede llevar scripts, imágenes ni nada de fuera.".into()); }
    if regex::Regex::new(r#"href\s*=\s*["'][^#"']"#).unwrap().is_match(&low) || regex::Regex::new(r#"url\(\s*["']?[^#"')\s]"#).unwrap().is_match(&low) { return Err("El dibujo solo puede usar lo que lleva dentro: href y url() van a un id suyo.".into()); }
    let head = &svg[..svg.find('>').unwrap_or(0)];
    if !head.contains("viewBox") { return Err("Falta viewBox en el <svg>.".into()); }
    if !head.contains("xmlns=") { svg.insert_str(4, " xmlns=\"http://www.w3.org/2000/svg\""); }
    Ok(svg)
}
/// The width and the height a drawing says it has.
pub fn extent(svg: &str) -> Option<(f64, f64)> {
    let found = regex::Regex::new(r#"viewBox\s*=\s*["']\s*[-\d.]+[\s,]+[-\d.]+[\s,]+([\d.]+)[\s,]+([\d.]+)"#).unwrap().captures(svg)?;
    Some((found[1].parse().ok()?, found[2].parse().ok()?)).filter(|(w, h): &(f64, f64)| *w > 0.0 && *h > 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn art(kind: &str) -> Art { Art { kind: kind.into(), colours: ["#ff5a86", "#ff9238", "#6fbdf2"].map(String::from).to_vec(), grain: 0.3, ..Art::default() } }
    #[test]
    fn every_kind_is_drawn_the_same_each_time_and_weighs_little() {
        for kind in TILES.iter().chain(&FULL) {
            let svg = art(kind).svg().unwrap();
            assert!(svg.starts_with("<svg xmlns=") && svg.ends_with("</svg>") && !svg.contains("NaN") && !svg.contains("inf"), "{kind}: {}", &svg[..200.min(svg.len())]);
            assert!(svg.len() < 170_000, "{kind} pesa {}", svg.len());
            assert_eq!(art(kind).svg().unwrap(), svg);
            assert_eq!(made(&svg), Some(art(kind)));
            assert!(svg.matches("<").count() > 1 && svg.contains(if *kind == "grain" { "feTurbulence" } else { "#ff5a86" }), "{kind}");
        }
        assert!(art("nada").svg().is_none());
        assert_ne!(Art { seed: 2, ..art("mesh") }.svg(), art("mesh").svg());
    }
    #[test]
    fn what_repeats_says_the_size_of_its_box() {
        assert_eq!(Art { size: 20.0, ..art("dots") }.css("a.svg"), "url(\"a.svg\") 0 0 / 20px 20px");
        assert_eq!(art("mesh").css("a.svg"), "url(\"a.svg\") center / cover no-repeat");
    }
    #[test]
    fn a_line_of_equal_height_is_one_line() {
        // A hill in the middle: around it, one line that closes.
        let high: Vec<Vec<f64>> = (0..=10).map(|r| (0..=10).map(|c| 5.0 - (r as f64 - 5.0f64).hypot(c as f64 - 5.0)).collect()).collect();
        let lines = contour(&high, 2.0, 10.0);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].first(), lines[0].last());
        assert!(lines[0].iter().all(|p| ((p.0 - 50.0).hypot(p.1 - 50.0) - 30.0).abs() < 1.5));
    }
    #[test]
    fn a_drawing_of_a_model_carries_nothing_that_runs() {
        let good = "```svg\n<svg viewBox=\"0 0 40 20\"><defs><linearGradient id=\"a\"/></defs><path d=\"M0 0\" fill=\"url(#a)\"/><use href=\"#a\"/></svg>\n```";
        let kept = vector(good).unwrap();
        assert!(kept.starts_with("<svg xmlns=") && kept.ends_with("</svg>"));
        assert_eq!(extent(&kept), Some((40.0, 20.0)));
        for bad in ["<svg viewBox=\"0 0 1 1\"><script>1</script></svg>", "<svg viewBox=\"0 0 1 1\" onload=\"x()\"></svg>", "<svg viewBox=\"0 0 1 1\"><use href=\"/etc/passwd\"/></svg>",
            "<svg viewBox=\"0 0 1 1\"><rect fill=\"url(http://a.b/c)\"/></svg>", "<svg viewBox=\"0 0 1 1\"><image href=\"a.png\"/></svg>", "<svg></svg>", "nada", "<svg viewBox=\"0 0 1 1\">"] { assert!(vector(bad).is_err(), "{bad}"); }
        assert!(colour("#fff").is_some() && colour("rgb(1 2 3 / 50%)").is_some() && colour("tomato").is_some() && colour("url(x)").is_none() && colour("\"/><script>").is_none());
    }
}
