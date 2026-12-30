//! What an element of a design is filled with and the shadow it casts, read from CSS and written back: what the inspector changes.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape { Linear, Radial, Conic }
#[derive(Clone, PartialEq, Debug)]
pub struct Stop { pub colour: String, pub at: f64 }
#[derive(Clone, PartialEq, Debug)]
pub struct Gradient { pub shape: Shape, pub angle: f64, pub stops: Vec<Stop>, /// The words of a round one: where it is and how far it goes.
    pub place: String }
#[derive(Clone, PartialEq, Debug)]
pub enum Fill { Plain, Gradient(Gradient), /// A file, by its address.
    Image(String), /// Several one over another, or something that is not known here: it is left as it is.
    Other }

/// Cuts where that sign is outside of any bracket and of any quotes.
pub fn parts(text: &str, sign: char) -> Vec<&str> {
    let (mut deep, mut quote, mut from, mut all) = (0i32, None, 0, vec![]);
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) => if c == q { quote = None },
            (None, '"' | '\'') => quote = Some(c),
            (None, '(') => deep += 1,
            (None, ')') => deep -= 1,
            (None, c) if c == sign && deep == 0 => { all.push(text[from..i].trim()); from = i + c.len_utf8(); }
            _ => {}
        }
    }
    all.push(text[from..].trim());
    all.into_iter().filter(|p| !p.is_empty()).collect()
}
fn number(text: &str, unit: &str) -> Option<f64> { text.strip_suffix(unit)?.parse().ok().filter(|v: &f64| v.is_finite()) }
fn short(v: f64) -> String { let v = (v * 100.0).round() / 100.0; format!("{}", if v == 0.0 { 0.0 } else { v }) }

pub fn read(css: &str) -> Fill {
    let css = css.trim();
    if css.is_empty() || css == "none" { return Fill::Plain; }
    if parts(css, ',').len() > 1 { return Fill::Other; }
    if let Some(inside) = css.strip_prefix("url(").and_then(|c| c.strip_suffix(')')) { return Fill::Image(inside.trim_matches(['"', '\'']).into()); }
    gradient(css).map_or(Fill::Other, Fill::Gradient)
}
fn gradient(css: &str) -> Option<Gradient> {
    let (name, rest) = css.split_once('(')?;
    let shape = match name { "linear-gradient" => Shape::Linear, "radial-gradient" => Shape::Radial, "conic-gradient" => Shape::Conic, _ => return None };
    let mut all = parts(rest.strip_suffix(')')?, ',');
    let (mut angle, mut place) = (if shape == Shape::Linear { 180.0 } else { 0.0 }, String::new());
    let first = *all.first()?;
    let words: Vec<&str> = first.split_whitespace().collect();
    match shape {
        Shape::Linear => {
            let said = number(words[0], "deg").or_else(|| number(words[0], "turn").map(|v| v * 360.0)).or_else(|| (words[0] == "to").then(|| match words[1..] {
                ["top"] => 0.0, ["right"] => 90.0, ["left"] => 270.0, ["top", "right"] | ["right", "top"] => 45.0, ["bottom", "right"] | ["right", "bottom"] => 135.0,
                ["bottom", "left"] | ["left", "bottom"] => 225.0, ["top", "left"] | ["left", "top"] => 315.0, _ => 180.0 }));
            if let Some(v) = said { if words.len() > 1 && words[0] != "to" { return None; } angle = v; all.remove(0); }
        }
        _ => if words.iter().any(|w| matches!(*w, "at" | "circle" | "ellipse" | "from" | "farthest-corner" | "farthest-side" | "closest-side" | "closest-corner")) || words[0].starts_with(|c: char| c.is_ascii_digit()) {
            let mut words = words;
            if words[0] == "from" { angle = number(words.get(1)?, "deg")?; words.drain(..2); }
            place = words.join(" ");
            all.remove(0);
        },
    }
    let count = all.len();
    if count < 2 { return None; }
    let mut stops: Vec<(String, Option<f64>)> = vec![];
    for part in all {
        // The place goes after the colour, and a colour may have spaces only inside its brackets.
        let bits = parts(part, ' ');
        let at = |t: &str| number(t, "%").or_else(|| number(t, "deg").map(|v| v / 3.6));
        match bits[..] { [c] if at(c).is_none() => stops.push((c.into(), None)), [c, p] => stops.push((c.into(), Some(at(p)?))), _ => return None }
    }
    // The ones that say nothing share what there is between the others.
    stops[0].1.get_or_insert(0.0);
    stops[count - 1].1.get_or_insert(100.0);
    let mut i = 0;
    while i < count {
        if stops[i].1.is_none() {
            let to = (i..count).find(|k| stops[*k].1.is_some())?;
            let (a, b) = (stops[i - 1].1?, stops[to].1?);
            for k in i..to { stops[k].1 = Some(a + (b - a) * (k + 1 - i) as f64 / (to + 1 - i) as f64); }
            i = to;
        }
        i += 1;
    }
    Some(Gradient { shape, angle, place, stops: stops.into_iter().map(|(colour, at)| Stop { colour, at: at.unwrap_or(0.0) }).collect() })
}
impl Gradient {
    pub fn between(a: &str, b: &str) -> Gradient { Gradient { shape: Shape::Linear, angle: 135.0, place: String::new(), stops: vec![Stop { colour: a.into(), at: 0.0 }, Stop { colour: b.into(), at: 100.0 }] } }
    pub fn css(&self) -> String {
        let stops = self.stops.iter().map(|s| format!("{} {}%", s.colour, short(s.at))).collect::<Vec<_>>().join(", ");
        match self.shape {
            Shape::Linear => format!("linear-gradient({}deg, {stops})", short(self.angle)),
            Shape::Radial => format!("radial-gradient({}, {stops})", if self.place.is_empty() { "circle at 50% 50%" } else { &self.place }),
            Shape::Conic => format!("conic-gradient(from {}deg{}, {stops})", short(self.angle), if self.place.starts_with("at ") { format!(" {}", self.place) } else { String::new() }),
        }
    }
    /// The same colours in another shape.
    pub fn shaped(&self, shape: Shape) -> Gradient { if shape == self.shape { return self.clone(); } Gradient { shape, place: String::new(), ..self.clone() } }
    /// One more, in the middle of the widest gap. It says which one it is.
    pub fn more(&mut self) -> usize {
        let i = (1..self.stops.len()).max_by(|a, b| (self.stops[*a].at - self.stops[*a - 1].at).total_cmp(&(self.stops[*b].at - self.stops[*b - 1].at))).unwrap_or(1);
        let at = (self.stops[i - 1].at + self.stops[i].at) / 2.0;
        self.stops.insert(i, Stop { colour: self.stops[i].colour.clone(), at });
        i
    }
    pub fn turned(&mut self) { self.stops.reverse(); for s in &mut self.stops { s.at = 100.0 - s.at; } }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Shadow { pub x: f64, pub y: f64, pub blur: f64, pub spread: f64, pub colour: String, pub inset: bool }
/// The shadows of an element, the first one on top. `None` when one of them is not told in points.
pub fn shadows(css: &str) -> Option<Vec<Shadow>> {
    let css = css.trim();
    if css.is_empty() || css == "none" { return Some(vec![]); }
    parts(css, ',').into_iter().map(|one| {
        let (mut sizes, mut colour, mut inset) = (vec![], None, false);
        for bit in parts(one, ' ') {
            if bit == "inset" { inset = true; } else if let Some(v) = number(bit, "px").or_else(|| (bit == "0").then_some(0.0)) { sizes.push(v); }
            else if colour.is_none() && !bit.starts_with(|c: char| c.is_ascii_digit() || c == '-' || c == '.') { colour = Some(bit.to_owned()); } else { return None; }
        }
        (2..=4).contains(&sizes.len()).then(|| Shadow { x: sizes[0], y: sizes[1], blur: sizes.get(2).copied().unwrap_or(0.0), spread: sizes.get(3).copied().unwrap_or(0.0), colour: colour.unwrap_or_else(|| "currentColor".into()), inset })
    }).collect()
}
pub fn cast(all: &[Shadow]) -> String {
    if all.is_empty() { return "none".into(); }
    all.iter().map(|s| format!("{}{}px {}px {}px {}px {}", if s.inset { "inset " } else { "" }, short(s.x), short(s.y), short(s.blur.max(0.0)), short(s.spread), s.colour)).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_gradient_is_read_and_written_the_same() {
        for css in ["linear-gradient(135deg, #ff0000 0%, rgba(0, 0, 0, 0.5) 40%, var(--a, #fff) 100%)", "radial-gradient(circle at 50% 50%, #fff 0%, #000 100%)", "conic-gradient(from 90deg at 20% 30%, red 0%, blue 100%)"] {
            let Fill::Gradient(g) = read(css) else { panic!("{css}") };
            assert_eq!(g.css(), css);
        }
        let Fill::Gradient(g) = read("linear-gradient(to right, red, lime, blue 80%, #fff)") else { panic!() };
        assert_eq!((g.angle, g.stops.iter().map(|s| s.at).collect::<Vec<_>>()), (90.0, vec![0.0, 40.0, 80.0, 100.0]));
        assert_eq!(read("linear-gradient(red, blue), url(a.png)"), Fill::Other);
        assert_eq!(read("linear-gradient(in oklch, red, blue 30px)"), Fill::Other);
        assert_eq!((read("none"), read("url(\"bruh-canvas://media/a/b.svg\")")), (Fill::Plain, Fill::Image("bruh-canvas://media/a/b.svg".into())));
        for cut in ["linear-gradient(", "linear-gradient()", "radial-gradient(,)", "conic-gradient(from)", "conic-gradient(from x, a, b)", ")(", "linear-gradient( , , )"] { read(cut); }
    }
    #[test]
    fn a_stop_is_added_where_there_is_most_room() {
        let mut g = Gradient::between("red", "blue");
        g.stops.insert(1, Stop { colour: "lime".into(), at: 20.0 });
        assert_eq!((g.more(), g.stops[2].at), (2, 60.0));
        g.turned();
        assert_eq!((g.stops[0].colour.as_str(), g.stops[1].at), ("blue", 40.0));
    }
    #[test]
    fn shadows_go_both_ways() {
        // As a page tells it, with the colour first.
        let all = shadows("rgba(0, 0, 0, 0.2) 0px 8px 24px -4px, inset 0 1px #fff").unwrap();
        assert_eq!((all.len(), all[0].y, all[0].spread, all[1].inset), (2, 8.0, -4.0, true));
        assert_eq!(cast(&all), "0px 8px 24px -4px rgba(0, 0, 0, 0.2), inset 0px 1px 0px 0px #fff");
        assert_eq!((shadows("none"), shadows("0 1em red"), cast(&[])), (Some(vec![]), None, "none".into()));
    }
}
