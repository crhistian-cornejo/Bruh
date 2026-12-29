//! Sequences: who takes part side by side, and what they say to each other from top to bottom.
use super::{Drawing, EDGES, Edge, Group, LETTER, LINE, Node, SMALL, Shape, Tip, clean, wide, widest, wrap};

struct Actor { id: String, lines: Vec<String>, round: bool }
enum Step { Say { a: usize, b: usize, words: Vec<String>, dashed: bool, end: Tip }, Note { from: usize, to: usize, side: i8, words: Vec<String> }, Open(String), Else(String), Close }

pub fn read(lines: &[&str]) -> Option<Drawing> {
    let (mut actors, mut steps, mut title, mut deep, mut counted) = (Vec::<Actor>::new(), vec![], None, vec![], false);
    let who = |actors: &mut Vec<Actor>, id: &str| -> Option<usize> {
        let id = id.trim().trim_start_matches(['+', '-']);
        if id.is_empty() { return None; }
        if let Some(at) = actors.iter().position(|a| a.id == id) { return Some(at); }
        actors.push(Actor { id: id.into(), lines: wrap(id, LETTER, 130.0), round: false });
        Some(actors.len() - 1)
    };
    for line in lines {
        let line = line.trim_end_matches(';');
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "autonumber" => counted = true,
            "title" | "title:" => title = Some(clean(rest)),
            "activate" | "deactivate" | "create" | "destroy" | "link" | "links" | "accTitle:" | "accDescr:" => {}
            "participant" | "actor" => {
                let (id, name) = rest.split_once(" as ").unwrap_or((rest, rest));
                let at = who(&mut actors, id)?;
                (actors[at].lines, actors[at].round) = (wrap(name, LETTER, 130.0), word == "actor");
            }
            // A box or a coloured ground says nothing by itself.
            "box" | "rect" => deep.push(false),
            "alt" | "opt" | "loop" | "par" | "critical" | "break" => { deep.push(true); let name = match word { "alt" => t!("si"), "opt" => t!("opcional"), "loop" => t!("repite"), "par" => t!("a la vez"), "critical" => t!("crítico"), _ => t!("corta") }; steps.push(Step::Open(format!("{name} · {}", clean(rest)).trim_end_matches(" · ").to_owned())); }
            "else" | "and" | "option" => { if deep.last() != Some(&true) { return None; } steps.push(Step::Else(clean(rest))); }
            "end" => if deep.pop()? { steps.push(Step::Close); },
            "Note" | "note" => {
                let (place, words) = rest.split_once(':')?;
                let (side, names) = if let Some(n) = place.strip_prefix("over ") { (0, n) } else if let Some(n) = place.strip_prefix("left of ") { (-1, n) } else if let Some(n) = place.strip_prefix("right of ") { (1, n) } else { return None };
                let mut all = names.split(',').map(|n| who(&mut actors, n)).collect::<Option<Vec<_>>>()?;
                all.sort();
                steps.push(Step::Note { from: all[0], to: *all.last()?, side, words: wrap(words, SMALL, 170.0) });
            }
            _ => {
                // The longest first: `-->>` has a `->` inside.
                const ARROWS: [(&str, bool, Tip); 10] = [("<<-->>", true, Tip::Arrow), ("<<->>", false, Tip::Arrow), ("-->>", true, Tip::Arrow), ("->>", false, Tip::Arrow), ("--x", true, Tip::Cross), ("-x", false, Tip::Cross), ("--)", true, Tip::Open), ("-)", false, Tip::Open), ("-->", true, Tip::None), ("->", false, Tip::None)];
                let (names, words) = line.split_once(':').unwrap_or((line, ""));
                let (at, (mark, dashed, end)) = ARROWS.iter().filter_map(|a| Some((names.find(a.0)?, *a))).min_by_key(|(at, a)| (*at, usize::MAX - a.0.len()))?;
                let (a, b) = (who(&mut actors, &names[..at])?, who(&mut actors, &names[at + mark.len()..])?);
                steps.push(Step::Say { a, b, words: wrap(words, SMALL, 210.0), dashed, end });
            }
        }
    }
    if !deep.is_empty() || actors.is_empty() || actors.len() > 12 || steps.is_empty() || steps.len() > EDGES { return None; }
    if counted { let mut n = 0; for s in &mut steps { if let Step::Say { words, .. } = s { n += 1; match words.first_mut() { Some(w) => *w = format!("{n}. {w}"), None => words.push(format!("{n}.")) } } } }
    Some(lay(actors, steps, title))
}

fn lay(actors: Vec<Actor>, steps: Vec<Step>, title: Option<String>) -> Drawing {
    let n = actors.len();
    let size: Vec<f32> = actors.iter().map(|a| (widest(&a.lines, LETTER) + 26.0).max(56.0)).collect();
    let head = actors.iter().map(|a| a.lines.len()).max().unwrap_or(1) as f32 * LINE + 16.0;
    // Between each two, what is said right there fits; what crosses several shares it out.
    let mut gap: Vec<f32> = (1..n).map(|i| (size[i - 1] + size[i]) / 2.0 + 24.0).collect();
    let (mut before, mut after) = (size[0] / 2.0, size[n - 1] / 2.0);
    let mut need = |from: usize, to: usize, wide: f32| { let now: f32 = gap[from..to].iter().sum(); if wide > now { let more = (wide - now) / (to - from) as f32; for g in &mut gap[from..to] { *g += more; } } };
    for s in &steps {
        match s {
            Step::Say { a, b, words, .. } if a != b => need(*a.min(b), *a.max(b), widest(words, SMALL) + 30.0),
            Step::Say { a, words, .. } => { let w = widest(words, SMALL).max(26.0) + 38.0; if a + 1 < n { need(*a, a + 1, w) } else { after = after.max(w) } }
            Step::Note { from, to, side: 0, words } => { let w = widest(words, SMALL) + 20.0; if from == to { let half = w / 2.0; if *from > 0 { need(from - 1, *from, half + 14.0) } else { before = before.max(half) } if from + 1 < n { need(*from, from + 1, half + 14.0) } else { after = after.max(half) } } else { need(*from, *to, w - 24.0) } }
            Step::Note { from, side, words, .. } => { let w = widest(words, SMALL) + 32.0; if *side < 0 { if *from > 0 { need(from - 1, *from, w) } else { before = before.max(w) } } else if from + 1 < n { need(*from, from + 1, w) } else { after = after.max(w) } }
            _ => {}
        }
    }
    // Frames go around all of them, one inside of another.
    let most = { let (mut now, mut most) = (0usize, 0usize); for s in &steps { match s { Step::Open(_) => { now += 1; most = most.max(now); } Step::Close => now -= 1, _ => {} } } most as f32 };
    let edge = 2.0 + most * 10.0;
    let mut x = vec![edge + before];
    for g in &gap { x.push(x[x.len() - 1] + g); }
    let mut width = x[n - 1] + after + edge;
    for s in &steps { if let Step::Open(t) | Step::Else(t) = s { width = width.max(wide(t, SMALL) + 2.0 * edge + 24.0); } }
    let (mut nodes, mut edges, mut groups, mut open) = (vec![], vec![], vec![], Vec::<(f32, String)>::new());
    let mut y = 2.0 + head + 14.0;
    for s in steps {
        match s {
            Step::Say { a, b, words, dashed, end } => {
                let tall = words.len() as f32 * 14.0;
                if a == b {
                    let mid = y + 10.0 + tall.max(16.0) / 2.0;
                    let w = widest(&words, SMALL);
                    edges.push(Edge { points: vec![(x[a], mid - 8.0), (x[a] + 24.0, mid - 8.0), (x[a] + 24.0, mid + 8.0), (x[a], mid + 8.0)], dashed, thick: false, curved: false, start: Tip::None, end, label: words, at: (x[a] + 32.0 + w / 2.0, mid) });
                    y = mid + tall.max(16.0) / 2.0 + 10.0;
                } else {
                    let line = y + tall + 6.0;
                    edges.push(Edge { points: vec![(x[a], line), (x[b], line)], dashed, thick: false, curved: false, start: Tip::None, end, label: words, at: ((x[a] + x[b]) / 2.0, line - tall / 2.0 - 3.0) });
                    y = line + 14.0;
                }
            }
            Step::Note { from, to, side, words } => {
                let (w, h) = (widest(&words, SMALL) + 20.0, words.len() as f32 * 14.0 + 12.0);
                let (left, w) = match side { 0 if from == to => (x[from] - w / 2.0, w), 0 => { let w = w.max(x[to] - x[from] + 24.0); ((x[from] + x[to] - w) / 2.0, w) } s if s < 0 => (x[from] - w - 10.0, w), _ => (x[from] + 10.0, w) };
                nodes.push(Node { x: left.max(0.0), y: y + 2.0, w, h, shape: Shape::Note, lines: words });
                y += h + 14.0;
            }
            Step::Open(name) => { open.push((y, name)); y += 28.0; }
            Step::Else(name) => {
                let inset = open.len() as f32 * 10.0 - 8.0;
                let w = wide(&name, SMALL);
                y += 4.0;
                edges.push(Edge { points: vec![(inset, y), (width - inset, y)], dashed: true, thick: false, curved: false, start: Tip::None, end: Tip::None, at: if name.is_empty() { (0.0, 0.0) } else { (inset + 10.0 + w / 2.0, y + 12.0) }, label: if name.is_empty() { vec![] } else { vec![name] } });
                y += 24.0;
            }
            Step::Close => if let Some((top, title)) = open.pop() { let inset = open.len() as f32 * 10.0 + 2.0; groups.push(Group { x: inset, y: top, w: width - inset * 2.0, h: y - top + 2.0, title }); y += 14.0; },
        }
    }
    let height = y + 4.0;
    // The line of life of each, under all that is said.
    let mut all: Vec<Edge> = x.iter().map(|&x| Edge { points: vec![(x, 2.0 + head), (x, height)], dashed: true, thick: false, curved: false, start: Tip::None, end: Tip::None, label: vec![], at: (0.0, 0.0) }).collect();
    all.append(&mut edges);
    nodes.extend(actors.into_iter().enumerate().map(|(i, a)| Node { x: x[i] - size[i] / 2.0, y: 2.0, w: size[i], h: head, shape: if a.round { Shape::Pill } else { Shape::Box }, lines: a.lines }));
    groups.reverse();
    Drawing { title, width, height, groups, edges: all, nodes }
}

#[cfg(test)]
mod tests {
    use crate::{Shape, Tip, read, tests::sound};
    #[test]
    fn who_speaks_to_whom_and_in_what_order() {
        let d = read("sequenceDiagram\n  autonumber\n  actor U as Usuario\n  participant A as API\n  U->>+A: Pide el informe\n  A->>B: Consulta\n  B-->>A: Datos\n  Note over A,B: Dura unos segundos\n  A->>A: Resume\n  alt Todo bien\n    A-->>-U: Informe\n  else Falla\n    A--xU: Error\n  end").unwrap();
        sound(&d);
        assert_eq!(d.nodes.iter().map(|n| n.lines.join(" ")).collect::<Vec<_>>(), ["Dura unos segundos", "Usuario", "API", "B"]);
        assert_eq!((d.nodes[0].shape, d.nodes[1].shape), (Shape::Note, Shape::Pill));
        let said: Vec<_> = d.edges.iter().filter(|e| !e.label.is_empty()).map(|e| (e.label.join(" "), e.dashed, e.end)).collect();
        assert_eq!(said[0], ("1. Pide el informe".into(), false, Tip::Arrow));
        assert_eq!(said[2], ("3. Datos".into(), true, Tip::Arrow));
        assert_eq!(said[6].2, Tip::Cross);
        assert_eq!(d.groups[0].title, "si · Todo bien");
        // From top to bottom, as it is told.
        let tops: Vec<f32> = d.edges[3..].iter().map(|e| e.points[0].1).collect();
        assert!(tops.windows(2).all(|w| w[0] < w[1]), "{tops:?}");
    }
    #[test]
    fn half_of_one_is_not_drawn() { for t in ["sequenceDiagram\n A->>B: x\n loop y", "sequenceDiagram\n A y B", "sequenceDiagram\n end"] { assert_eq!(read(t), None, "{t}"); } }
}
