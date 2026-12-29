//! An answer in the pieces that are drawn apart, as `ReplyBlock.swift` reads it: the words, and each thing that stands on its
//! own (code, a chart, a table). The words between them stay as the Markdown they were.
#[cfg(feature = "puppet")]
use super::chart;
use super::{ask, chart::Chart, code::Code, places, results, spec::{self, ChartSpec}, table::Table, timeline, weather};
use crate::math::find;
use bruh_core::ui::{self, Ui};
use gpui::SharedString;

pub enum Block {
    Text(SharedString),
    Code(Code),
    /// A formula in a fence of its own: its LaTeX.
    Math(String),
    Table(Table),
    Chart(Box<Chart>),
    /// A diagram that could be laid out; one that could not is the code it was.
    Diagram(Box<super::diagram::Diagram>),
    /// A chart fence still waiting for its end.
    Drawing,
    /// A chart or a block of the generated interface that cannot be drawn: what, why, and its source.
    Broken(&'static str, String, Code),
    Places(Box<places::State>),
    Cards(Box<results::State>),
    Timeline(Box<timeline::State>),
    Weather(Box<weather::State>),
    Ask(Box<ask::State>),
    /// A block of the interface still waiting for its end.
    Waiting(String),
}
impl Block {
    /// The air over it. Headings keep the same 14 px top margin as inside a text block so streaming and finished answers match.
    pub fn space(&self) -> f32 {
        if let Block::Text(words) = self {
            let first = words.trim_start();
            let hashes = first.bytes().take_while(|b| *b == b'#').count();
            if (1..=6).contains(&hashes) && first.as_bytes().get(hashes) == Some(&b' ') { return 14.0; }
        }
        9.0
    }
}

/// What the split finds, without anything to draw it with.
#[derive(Debug, PartialEq)]
pub enum Piece {
    Text(String),
    Code { language: String, text: String, open: bool },
    Table(Vec<Vec<String>>),
}
pub const CHARTS: [&str; 4] = ["chart", "bruh-chart", "grafica", "gráfica"];

fn rule(cells: &[String]) -> bool { cells.iter().all(|c| !c.is_empty() && c.chars().all(|c| "-: ".contains(c))) }

pub fn pieces(text: &str) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![];
    let mut words: Vec<&str> = vec![];
    let mut inside = None;
    // A table goes on only while nothing comes between its lines.
    let mut table = false;
    let flush = |words: &mut Vec<&str>, out: &mut Vec<Piece>| {
        while words.first().is_some_and(|l| l.trim().is_empty()) { words.remove(0); }
        while words.last().is_some_and(|l| l.trim().is_empty()) { words.pop(); }
        if !words.is_empty() { out.push(Piece::Text(words.join("\n"))); words.clear(); }
    };
    let rows: Vec<&str> = text.split('\n').collect();
    let mut skip = 0;
    for (n, row) in rows.iter().copied().enumerate() {
        if n < skip { continue; }
        let row = row.strip_suffix('\r').unwrap_or(row);
        let line = row.trim();
        if let Some(sign) = crate::speech::fence(line, inside) {
            inside = if inside.is_none() { Some(sign) } else { None };
            table = false;
            if inside.is_some() { flush(&mut words, &mut out); out.push(Piece::Code { language: line.trim_start_matches(sign).trim().to_lowercase(), text: String::new(), open: true }); }
            else if let Some(Piece::Code { text, open, .. }) = out.last_mut() {
                if text.is_empty() { out.pop(); } else { *open = false; }
            }
            continue;
        }
        if inside.is_some() {
            if let Some(Piece::Code { text, .. }) = out.last_mut() {
                if !text.is_empty() { text.push('\n'); }
                text.push_str(row);
            }
            continue;
        }
        // The lines of a formula stay with the words, whole: a bar in one of them does not make a table.
        if let Some(formula) = find::display(&rows[n..]) {
            words.extend(rows[n..n + formula.lines].iter().copied());
            (skip, table) = (n + formula.lines, false);
            continue;
        }
        if line.starts_with('|') {
            let found = find::cells(line);
            if table { if !rule(&found) { if let Some(Piece::Table(rows)) = out.last_mut() { rows.push(found); } } }
            else if !rule(&found) { flush(&mut words, &mut out); out.push(Piece::Table(vec![found])); table = true; }
            continue;
        }
        table = false;
        if let Some((text, lines)) = crate::speech::indented(&rows, n) {
            flush(&mut words, &mut out);
            out.push(Piece::Code { language: String::new(), text, open: false });
            skip = n + lines;
            continue;
        }
        words.push(row);
    }
    flush(&mut words, &mut out);
    out
}

pub fn split(text: &str) -> Vec<Block> {
    pieces(text).into_iter().map(|p| match p {
        Piece::Text(words) => Block::Text(words.into()),
        Piece::Table(rows) => Block::Table(Table::new(rows)),
        Piece::Code { language, text, open } if CHARTS.contains(&language.as_str()) => {
            if open { Block::Drawing }
            else { match ChartSpec::read(&text) { Ok(spec) => Block::Chart(Box::new(Chart::new(spec))), Err(spec::Problem(why)) => Block::Broken(mark!("la gráfica"), why, Code::new(text, "json")) } }
        }
        Piece::Code { language, text, open } if ui::LANGUAGES.contains(&language.as_str()) => {
            if open { Block::Waiting(language) } else { generated(&language, text) }
        }
        // While it is written it is code: half a diagram would jump with each line.
        Piece::Code { language, text, open } if language == "mermaid" && !open => match bruh_diagram::read(&text) { Some(made) => Block::Diagram(Box::new(super::diagram::Diagram::new(made, text))), None => Block::Code(Code::new(text, &language)) },
        Piece::Code { language, text, .. } => match find::fenced(&language, &text) { Some(tex) => Block::Math(tex.to_owned()), None => Block::Code(Code::new(text, &language)) },
    }).collect()
}

/// A block the model asked to be drawn, or why it cannot be and what it said.
fn generated(language: &str, text: String) -> Block {
    match ui::read(language, &text) {
        Ok(Ui::Places(p)) => Block::Places(Box::new(places::State::new(p))),
        Ok(Ui::Cards(c)) => Block::Cards(Box::new(results::State::new(c))),
        Ok(Ui::Timeline(t)) => Block::Timeline(Box::new(timeline::State::new(t))),
        Ok(Ui::Weather(w)) => Block::Weather(Box::new(weather::State::new(w))),
        Ok(Ui::Ask(a)) => Block::Ask(Box::new(ask::State::new(a))),
        Err(why) => Block::Broken(match language { "places" => mark!("el mapa"), "cards" => mark!("las fichas"), "timeline" => mark!("el itinerario"), "weather" => mark!("el clima"), _ => mark!("la pregunta") }, why, Code::new(text, "json")),
    }
}

/// What a script does with the blocks, as a finger would.
#[cfg(feature = "puppet")]
pub fn puppet(a: &mut super::Answer, what: &str, x: Option<usize>, y: Option<usize>, window: &mut gpui::Window, cx: &mut gpui::Context<super::Answer>) {
    if what == "checks" { a.review.open = !a.review.open; return cx.notify(); }
    for at in 0..a.blocks.len() {
        match (&a.blocks[at], what) {
            (Block::Places(_), "focus") => places::focus(a, at, x.map(|i| i.saturating_sub(1)), true, cx),
            (Block::Places(_), "enlarge") => places::enlarge(a, at, window, cx),
            (Block::Chart(_), "list") => chart::list(a, at, cx),
            (Block::Chart(_), "origin") => super::origin::turn(a, at, cx),
            (Block::Chart(_), "again") => super::origin::again(a, at, cx),
            (Block::Chart(_), "series") => if let (Some(Block::Chart(c)), Some(s)) = (a.blocks.get_mut(at), x) { c.toggle(s); cx.notify(); },
            (Block::Diagram(_), "list") => super::diagram::turn(a, at, cx),
            (Block::Chart(_) | Block::Diagram(_), "keep") => chart::puppet_save(a, at, format!("{}/grafica-{at}.png", std::env::var("BRUH_NATIVE_HOME").unwrap_or_default()), cx),
            (Block::Table(_), "sort") => if let (Some(Block::Table(t)), Some(j)) = (a.blocks.get_mut(at), x) { t.turn(j); cx.notify(); },
            (Block::Ask(_), "touch") => if let (Some(Block::Ask(s)), Some(f), Some(k)) = (a.blocks.get_mut(at), x, y) { s.puppet_touch(f, k); cx.notify(); },
            (Block::Ask(_), "write") => ask::press(a, at, window, cx),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    // The same cases as `Tests/Smoke/Chat.swift` and `Musica.swift`.
    use super::{Piece, pieces};
    fn code(language: &str, text: &str, open: bool) -> Piece { Piece::Code { language: language.into(), text: text.into(), open } }
    #[test]
    fn weather_waits_for_the_fence_and_preserves_bad_json() {
        use super::{Block, split};
        let open = "```weather\n{\"location\":\"A\",\"temp\":0,\"unit\":\"C\",\"condition\":\"Fog\"}";
        assert!(matches!(&split(open)[..], [Block::Waiting(name)] if name == "weather"));
        assert!(matches!(&split(&format!("{open}\n```"))[..], [Block::Weather(_)]));
        assert!(matches!(&split("```weather\n{\n```")[..], [Block::Broken("el clima", _, code)] if code.text.as_ref() == "{"));
    }
    #[test]
    fn a_fenced_chart_is_open_until_its_end_arrives() {
        assert_eq!(pieces("Mira:\n```chart\n{\"kind\":").last(), Some(&code("chart", "{\"kind\":", true)));
        assert_eq!(pieces("Mira:\n```chart\n{}\n```\nListo."), [Piece::Text("Mira:".into()), code("chart", "{}", false), Piece::Text("Listo.".into())]);
    }
    #[test]
    fn what_has_its_own_frame_stays_apart() {
        let mixed = pieces("Uno\n- Dos\n\n| A | B |\n|---|---|\n| 1 | **2** |\n\nFin");
        let rows = vec![vec!["A".to_owned(), "B".to_owned()], vec!["1".to_owned(), "**2**".to_owned()]];
        assert_eq!(mixed, [Piece::Text("Uno\n- Dos".into()), Piece::Table(rows), Piece::Text("Fin".into())]);
        let more = pieces("Mira:\n```swift\nlet a = 1\n\nlet b = 2\n```\n| Uno | Dos |\n|---|:-:|\n| 1 | **2** |\nFin\n```");
        assert!(more.len() == 5 && more[4] == code("", "", true));
        assert_eq!(more[1], code("swift", "let a = 1\n\nlet b = 2", false));
        let formula = pieces("Sea:\n$$\n|x| = 1\n$$\n| $P(A|B)$ | 2 |\n|---|---|");
        assert_eq!(formula, [Piece::Text("Sea:\n$$\n|x| = 1\n$$".into()), Piece::Table(vec![vec!["$P(A|B)$".into(), "2".into()]])]);
    }
    #[test]
    fn headings_after_blocks_keep_their_spacing() {
        assert_eq!(super::Block::Text("## Sección".into()).space(), 14.0);
        assert_eq!(super::Block::Text("Párrafo".into()).space(), 9.0);
        assert_eq!(super::Block::Text("#sin-espacio".into()).space(), 9.0);
    }
}
