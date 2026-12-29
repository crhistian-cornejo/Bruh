//! Flowcharts: read into nodes, lines and frames, and laid out in layers: each node one step after the furthest of the ones that
//! lead to it, ordered so that few lines cross, and moved towards what they are joined to.
use super::{Drawing, EDGES, Edge, Group, LETTER, LINE, NODES, Node, SMALL, Shape, Tip, clean, wide, widest, wrap};
use std::collections::HashMap;

struct Item { lines: Vec<String>, shape: Shape, group: Option<usize> }
struct Link { a: usize, b: usize, label: Vec<String>, dashed: bool, thick: bool, hidden: bool, start: Tip, end: Tip, long: usize }
struct Frame { id: String, title: String, parent: Option<usize> }
#[derive(Default)]
struct Chart { items: Vec<Item>, ids: HashMap<String, usize>, links: Vec<Link>, frames: Vec<Frame>, inside: Vec<usize> }

const PAD: f32 = 2.0;
/// Between two layers and between two of the same one.
const DEEP: f32 = 40.0;
const BESIDE: f32 = 26.0;

pub fn read(first: &str, rest: &[&str]) -> Option<Drawing> {
    let mut head = first.splitn(2, ';');
    let way = head.next()?.split_whitespace().nth(1).unwrap_or("TB").to_uppercase();
    let (across, back) = match way.as_str() { "TB" | "TD" => (false, false), "BT" => (false, true), "LR" => (true, false), "RL" => (true, true), _ => return None };
    let mut chart = Chart::default();
    for line in head.next().into_iter().chain(rest.iter().copied()).flat_map(statements) { chart.line(line.trim())?; }
    if !chart.inside.is_empty() || chart.items.is_empty() || chart.items.len() > NODES || chart.links.len() > EDGES { return None; }
    chart.lay(across, back)
}
/// Several in one line are apart by `;`, unless it is inside of some words.
fn statements(line: &str) -> Vec<&str> {
    let (mut out, mut from, mut quoted, mut deep) = (vec![], 0, false, 0i32);
    for (i, c) in line.char_indices() {
        match c { '"' => quoted = !quoted, '[' | '(' | '{' if !quoted => deep += 1, ']' | ')' | '}' if !quoted => deep -= 1, ';' if !quoted && deep <= 0 => { out.push(&line[from..i]); from = i + 1; } _ => {} }
    }
    out.push(&line[from..]);
    out
}

impl Chart {
    fn line(&mut self, line: &str) -> Option<()> {
        let word = line.split_whitespace().next().unwrap_or("");
        match word {
            // Colours and clicks are of whoever paints it.
            "" | "classDef" | "class" | "style" | "linkStyle" | "click" | "direction" | "accTitle:" | "accDescr:" => return Some(()),
            "end" if line == "end" => { self.inside.pop()?; return Some(()); }
            "subgraph" => {
                let rest = line["subgraph".len()..].trim();
                let (id, title) = match rest.split_once('[') { Some((id, t)) if !rest.starts_with('"') => (id.trim(), clean(t.strip_suffix(']')?)), _ => (rest, clean(rest)) };
                self.frames.push(Frame { id: clean(id), title, parent: self.inside.last().copied() });
                self.inside.push(self.frames.len() - 1);
                return Some(());
            }
            _ => {}
        }
        let mut left = line;
        let mut before = self.several(&mut left)?;
        while !left.trim().is_empty() {
            let link = arrow(&mut left)?;
            let after = self.several(&mut left)?;
            for &a in &before { for &b in &after { self.links.push(Link { a, b, label: link.label.clone(), ..link }); } }
            before = after;
        }
        Some(())
    }
    /// `A & B`: several at once.
    fn several(&mut self, left: &mut &str) -> Option<Vec<usize>> {
        let mut all = vec![self.node(left)?];
        while let Some(rest) = left.trim_start().strip_prefix('&') { *left = rest; all.push(self.node(left)?); }
        Some(all)
    }
    fn node(&mut self, left: &mut &str) -> Option<usize> {
        let text = left.trim_start();
        let mut end = 0;
        for (i, c) in text.char_indices() {
            // A dash belongs to the name only between letters: `paso-1`, but not `A-->B` nor `A-.->B`.
            let joined = c == '-' && i > 0 && text[i + 1..].chars().next().is_some_and(char::is_alphanumeric) && text[..i].chars().last().is_some_and(char::is_alphanumeric);
            if c.is_alphanumeric() || c == '_' || joined || (c == '.' && i > 0 && text[i + 1..].chars().next().is_some_and(char::is_alphanumeric)) { end = i + c.len_utf8(); } else { break; }
        }
        if end == 0 { return None; }
        let (id, mut rest) = text.split_at(end);
        // The pairs that open and close a shape, the longest first.
        const SHAPES: [(&str, &str, Shape); 14] = [("(((", ")))", Shape::Circle), ("((", "))", Shape::Circle), ("([", "])", Shape::Pill), ("[(", ")]", Shape::Store), ("[[", "]]", Shape::Box), ("[/", "/]", Shape::Slant), ("[\\", "\\]", Shape::Slant), ("[/", "\\]", Shape::Slant), ("[\\", "/]", Shape::Slant), ("{{", "}}", Shape::Hexagon), ("[", "]", Shape::Box), ("(", ")", Shape::Round), ("{", "}", Shape::Diamond), (">", "]", Shape::Box)];
        let mut said = None;
        if rest.starts_with(['[', '(', '{', '>']) {
            said = SHAPES.iter().find_map(|&(open, close, shape)| {
                let inner = rest.strip_prefix(open)?;
                // Between quotes anything may be written, also what would close it.
                let at = if let Some(q) = inner.strip_prefix('"') { let end = q.find('"')? + 2; inner[end..].trim_start().starts_with(close).then(|| end + inner[end..].find(close).unwrap_or(0))? } else { inner.find(close)? };
                Some((inner[..at].to_owned(), shape, &inner[at + close.len()..]))
            }).map(|(words, shape, after)| { rest = after; (words, shape) });
            said.as_ref()?;
        }
        if let Some(after) = rest.strip_prefix(":::") { rest = after.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_' || c == '-'); }
        *left = rest;
        // A line to a frame goes to the first of what it holds.
        if said.is_none() && !self.ids.contains_key(id) && let Some(f) = self.frames.iter().position(|f| f.id == id) && let Some(n) = self.items.iter().position(|n| n.group == Some(f)) { return Some(n); }
        let group = self.inside.last().copied();
        let at = *self.ids.entry(id.to_owned()).or_insert_with(|| { self.items.push(Item { lines: vec![id.to_owned()], shape: Shape::Box, group }); self.items.len() - 1 });
        if self.items[at].group.is_none() { self.items[at].group = group; }
        if let Some((words, shape)) = said { let lines = wrap(&words, LETTER, if shape == Shape::Diamond { 120.0 } else { 190.0 }); (self.items[at].lines, self.items[at].shape) = (if lines.is_empty() { vec![String::new()] } else { lines }, shape); }
        Some(at)
    }

    fn size(&self, i: usize) -> (f32, f32) {
        let n = &self.items[i];
        let (w, h) = (widest(&n.lines, LETTER), n.lines.len() as f32 * LINE);
        match n.shape {
            Shape::Diamond => { let (w, h) = (w + 26.0, h + 14.0); (w * 1.45, (h * 1.75).max(52.0)) }
            Shape::Circle => { let d = (w * w + h * h).sqrt() + 14.0; (d, d) }
            Shape::Hexagon | Shape::Slant => (w + 48.0, h + 18.0),
            Shape::Store => (w + 28.0, h + 30.0),
            Shape::Pill => (w + 34.0, h + 16.0),
            _ => ((w + 26.0).max(44.0), h + 18.0),
        }
    }

    fn lay(&self, across: bool, back: bool) -> Option<Drawing> {
        let n = self.items.len();
        // The lines that close a circle go the other way while it is laid out.
        let mut next: Vec<Vec<usize>> = vec![vec![]; n];
        for (k, l) in self.links.iter().enumerate() { if l.a != l.b { next[l.a].push(k); } }
        let mut state = vec![0u8; n];
        let mut turned = vec![false; self.links.len()];
        for root in 0..n {
            if state[root] != 0 { continue; }
            let mut path = vec![(root, 0usize)];
            state[root] = 1;
            while let Some(top) = path.last_mut() {
                let (at, k) = *top;
                let Some(&link) = next[at].get(k) else { state[at] = 2; path.pop(); continue };
                top.1 += 1;
                let to = self.links[link].b;
                match state[to] { 0 => { state[to] = 1; path.push((to, 0)); } 1 => turned[link] = true, _ => {} }
            }
        }
        let ends = |k: usize| { let l = &self.links[k]; if turned[k] { (l.b, l.a) } else { (l.a, l.b) } };
        let mut layer = vec![0usize; n];
        for _ in 0..n { let mut moved = false; for (k, l) in self.links.iter().enumerate() { if l.a == l.b { continue; } let (a, b) = ends(k); if layer[b] < layer[a] + l.long { layer[b] = layer[a] + l.long; moved = true; } } if !moved { break; } }
        // What leads to something and nothing leads to it goes right before it, not at the start of everything.
        for i in 0..n {
            let (mut into, mut near) = (false, usize::MAX);
            for (k, l) in self.links.iter().enumerate() { if l.a == l.b { continue; } let (a, b) = ends(k); into |= b == i; if a == i { near = near.min(layer[b] - l.long); } }
            if !into && near != usize::MAX { layer[i] = near; }
        }
        // Each long line gets a place in every layer it goes through, so that it does not run over a box.
        let mut cells: Vec<Cell> = (0..n).map(|i| { let (w, h) = self.size(i); let (wide, deep) = if across { (h, w) } else { (w, h) }; Cell { layer: layer[i], wide, deep, real: true, group: self.items[i].group, at: 0.0 } }).collect();
        let mut routes: Vec<Vec<usize>> = vec![];
        let mut joins: Vec<(usize, usize, f32)> = vec![];
        for (k, l) in self.links.iter().enumerate() {
            let (a, b) = ends(k);
            let mut route = vec![a];
            if l.a != l.b {
                for step in layer[a] + 1..layer[b] {
                    let middle = step == (layer[a] + layer[b]) / 2 && !l.label.is_empty();
                    let room = if middle { let w = widest(&l.label, SMALL) + 12.0; if across { l.label.len() as f32 * 14.0 + 4.0 } else { w } } else { 8.0 };
                    let shared = if self.items[a].group == self.items[b].group { self.items[a].group } else { None };
                    cells.push(Cell { layer: step, wide: room, deep: 0.0, real: false, group: shared, at: 0.0 });
                    route.push(cells.len() - 1);
                }
                route.push(b);
                for w in route.windows(2) { let heavy = !cells[w[0]].real as u8 + !cells[w[1]].real as u8; joins.push((w[0], w[1], [1.0, 2.0, 6.0][heavy as usize])); }
            }
            routes.push(route);
        }
        let count = cells.iter().map(|c| c.layer).max()? + 1;
        let mut rows: Vec<Vec<usize>> = vec![vec![]; count];
        // As they come out of walking it, which keeps each branch together.
        let mut seen = vec![false; cells.len()];
        let mut heads: Vec<usize> = (0..cells.len()).collect();
        heads.sort_by_key(|&i| (cells[i].layer, i));
        for h in heads { let mut stack = vec![h]; while let Some(i) = stack.pop() { if std::mem::replace(&mut seen[i], true) { continue; } rows[cells[i].layer].push(i); for j in joins.iter().rev().filter(|j| j.0 == i) { stack.push(j.1); } } }
        let (mut up, mut down) = (vec![vec![]; cells.len()], vec![vec![]; cells.len()]);
        for &(a, b, w) in &joins { down[a].push((b, w)); up[b].push((a, w)); }
        let mut place = vec![0usize; cells.len()];
        let number = |rows: &[Vec<usize>], place: &mut [usize]| for row in rows { for (p, &i) in row.iter().enumerate() { place[i] = p; } };
        number(&rows, &mut place);
        let (mut best, mut least) = (rows.clone(), crossings(&rows, &down, &place));
        for turn in 0..12 {
            let order: Vec<usize> = if turn % 2 == 0 { (0..count).collect() } else { (0..count).rev().collect() };
            for r in order {
                let side = if turn % 2 == 0 { &up } else { &down };
                let key: HashMap<usize, f32> = rows[r].iter().map(|&i| (i, if side[i].is_empty() { place[i] as f32 } else { side[i].iter().map(|j| place[j.0] as f32).sum::<f32>() / side[i].len() as f32 })).collect();
                rows[r].sort_by(|a, b| key[a].total_cmp(&key[b]));
                // The ones of a frame stay side by side, where the middle of them is.
                self.together(&mut rows[r], &cells, &key);
                for (p, &i) in rows[r].iter().enumerate() { place[i] = p; }
            }
            let now = crossings(&rows, &down, &place);
            if now < least { (best, least) = (rows.clone(), now); }
        }
        let rows = best;
        // Across: each as near as it can to what it is joined to, in its order and with its air.
        let air = |a: usize, b: usize, cells: &[Cell]| (cells[a].wide + cells[b].wide) / 2.0 + if cells[a].real && cells[b].real { BESIDE } else { 16.0 } + if cells[a].group != cells[b].group { 22.0 * self.apart(cells[a].group, cells[b].group) as f32 } else { 0.0 };
        for row in &rows { let mut x = 0.0; for (k, &i) in row.iter().enumerate() { if k > 0 { x += air(row[k - 1], i, &cells); } cells[i].at = x; } let mid = x / 2.0; for &i in row { cells[i].at -= mid; } }
        for turn in 0..24 {
            let order: Vec<usize> = if turn % 2 == 0 { (0..count).collect() } else { (0..count).rev().collect() };
            for r in order {
                let wanted: Vec<(f32, f32)> = rows[r].iter().map(|&i| {
                    let near: Vec<(usize, f32)> = match turn { t if t >= 20 => up[i].iter().chain(&down[i]).copied().collect(), t if t % 2 == 0 => up[i].clone(), _ => down[i].clone() };
                    let weight: f32 = near.iter().map(|n| n.1).sum();
                    if weight == 0.0 { (cells[i].at, 0.05) } else { (near.iter().map(|n| cells[n.0].at * n.1).sum::<f32>() / weight, weight) }
                }).collect();
                let mut offset = vec![0.0; rows[r].len()];
                for k in 1..rows[r].len() { offset[k] = offset[k - 1] + air(rows[r][k - 1], rows[r][k], &cells); }
                // The least that all move together keeping their order: neighbours that would step on each other become one.
                let mut blocks: Vec<(f32, f32, usize)> = vec![];
                for (k, &(want, weight)) in wanted.iter().enumerate() {
                    blocks.push((want - offset[k], weight, 1));
                    while blocks.len() > 1 && blocks[blocks.len() - 2].0 > blocks[blocks.len() - 1].0 { let (b, a) = (blocks.pop().unwrap(), blocks.pop().unwrap()); blocks.push(((a.0 * a.1 + b.0 * b.1) / (a.1 + b.1), a.1 + b.1, a.2 + b.2)); }
                }
                let mut k = 0;
                for (x, _, many) in blocks { for _ in 0..many { cells[rows[r][k]].at = x + offset[k]; k += 1; } }
            }
        }
        // Down: each layer as deep as its deepest, with room for the words over the lines and for the names of the frames.
        let mut tops = vec![0.0f32; count];
        let mut middles = vec![0.0f32; count];
        for r in 0..count {
            let deep = rows[r].iter().map(|&i| cells[i].deep).fold(0.0, f32::max);
            middles[r] = tops[r] + deep / 2.0;
            if r + 1 < count {
                let words = self.links.iter().enumerate().filter(|(k, l)| !l.label.is_empty() && { let (a, b) = ends(*k); layer[a] == r && layer[b] == r + 1 }).map(|(_, l)| if across { widest(&l.label, SMALL) + 30.0 } else { l.label.len() as f32 * 14.0 + 26.0 }).fold(0.0, f32::max);
                let frames = self.frames.iter().enumerate().filter(|(f, _)| { let of = |r: usize| rows[r].iter().any(|&i| cells[i].real && self.holds(*f, cells[i].group)); of(r) != of(r + 1) }).count() as f32;
                tops[r + 1] = tops[r] + deep + DEEP.max(words) + frames * 20.0;
            }
        }
        let long = middles.last()? * 2.0;
        let put = |x: f32, y: f32| { let y = if back { long - y } else { y }; if across { (y, x) } else { (x, y) } };
        let mut nodes: Vec<Node> = (0..n).map(|i| { let (w, h) = self.size(i); let (x, y) = put(cells[i].at, middles[layer[i]]); Node { x: x - w / 2.0, y: y - h / 2.0, w, h, shape: self.items[i].shape, lines: self.items[i].lines.clone() } }).collect();
        // Several lines at the same side of a box do not leave from one point.
        let mut ports: HashMap<(usize, bool), Vec<(usize, f32)>> = HashMap::new();
        for (k, l) in self.links.iter().enumerate() { if l.a != l.b && !l.hidden { let r = &routes[k]; ports.entry((r[0], true)).or_default().push((k, cells[r[1]].at)); ports.entry((r[r.len() - 1], false)).or_default().push((k, cells[r[r.len() - 2]].at)); } }
        let mut shift: HashMap<(usize, bool), f32> = HashMap::new();
        for ((i, out), mut all) in ports {
            all.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
            let step = if matches!(self.items[i].shape, Shape::Diamond | Shape::Circle) { 0.0 } else { (cells[i].wide * 0.6 / all.len() as f32).min(16.0) };
            let mid = (all.len() as f32 - 1.0) / 2.0;
            for (p, (k, _)) in all.into_iter().enumerate() { shift.insert((k, out), (p as f32 - mid) * step); }
        }
        let mut edges = vec![];
        for (k, l) in self.links.iter().enumerate() {
            if l.hidden { continue; }
            if l.a == l.b {
                // To itself: a turn at its side.
                let b = &nodes[l.a];
                let (x, y) = (b.x + b.w, b.y + b.h / 2.0);
                let wide = widest(&l.label, SMALL);
                edges.push(Edge { points: vec![(x, y - 8.0), (x + 22.0, y - 8.0), (x + 22.0, y + 8.0), (x, y + 8.0)], dashed: l.dashed, thick: l.thick, curved: false, start: l.start, end: l.end, label: l.label.clone(), at: (x + 28.0 + wide / 2.0, y) });
                continue;
            }
            let route = &routes[k];
            let (a, b) = (route[0], route[route.len() - 1]);
            let mut points = vec![put(cells[a].at + shift.get(&(k, true)).unwrap_or(&0.0), middles[layer[a]] + cells[a].deep / 2.0)];
            for &i in &route[1..route.len() - 1] { points.push(put(cells[i].at, middles[cells[i].layer])); }
            points.push(put(cells[b].at + shift.get(&(k, false)).unwrap_or(&0.0), middles[layer[b]] - cells[b].deep / 2.0));
            // Its words where it was given room for them: in the layer of the middle or, between two that follow, half way.
            let half = (layer[a] + layer[b]) / 2;
            let mut at = match route[1..route.len() - 1].iter().find(|&&i| cells[i].layer == half) { Some(&i) => put(cells[i].at, middles[half]), None => { let (p, q) = (points[0], points[1]); ((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0) } };
            if turned[k] { points.reverse(); }
            if l.label.is_empty() { at = (0.0, 0.0); }
            edges.push(Edge { points, dashed: l.dashed, thick: l.thick, curved: true, start: l.start, end: l.end, label: l.label.clone(), at });
        }
        // Frames from the inside out, each around what it holds.
        let mut groups: Vec<Option<Group>> = self.frames.iter().map(|_| None).collect();
        for f in (0..self.frames.len()).rev() {
            let own = nodes.iter().zip(&self.items).filter(|(_, i)| i.group == Some(f)).map(|(n, _)| (n.x, n.y, n.x + n.w, n.y + n.h));
            let inner = self.frames.iter().enumerate().filter(|(_, g)| g.parent == Some(f)).filter_map(|(g, _)| groups[g].as_ref()).map(|g| (g.x, g.y, g.x + g.w, g.y + g.h));
            let Some(b) = own.chain(inner).reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3))) else { continue };
            let title = self.frames[f].title.clone();
            let w = (b.2 - b.0 + 24.0).max(wide(&title, SMALL) + 24.0);
            groups[f] = Some(Group { x: b.0 - 12.0, y: b.1 - 26.0, w, h: b.3 - b.1 + 38.0, title });
        }
        let mut groups: Vec<Group> = groups.into_iter().flatten().collect();
        // All of it to the corner of the page.
        let mut r = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        let mut hold = |x0: f32, y0: f32, x1: f32, y1: f32| r = (r.0.min(x0), r.1.min(y0), r.2.max(x1), r.3.max(y1));
        for n in &nodes { hold(n.x, n.y, n.x + n.w, n.y + n.h); }
        for g in &groups { hold(g.x, g.y, g.x + g.w, g.y + g.h); }
        for e in &edges { for p in &e.points { hold(p.0, p.1, p.0, p.1); } if !e.label.is_empty() { let (w, h) = (widest(&e.label, SMALL) / 2.0 + 4.0, e.label.len() as f32 * 7.0 + 2.0); hold(e.at.0 - w, e.at.1 - h, e.at.0 + w, e.at.1 + h); } }
        let (dx, dy) = (PAD - r.0, PAD - r.1);
        for n in &mut nodes { n.x += dx; n.y += dy; }
        for g in &mut groups { g.x += dx; g.y += dy; }
        for e in &mut edges { for p in &mut e.points { p.0 += dx; p.1 += dy; } e.at.0 += dx; e.at.1 += dy; }
        Some(Drawing { title: None, width: r.2 - r.0 + PAD * 2.0, height: r.3 - r.1 + PAD * 2.0, groups, edges, nodes })
    }
    /// Whether a frame holds what is in `group`, itself or in another inside of it.
    fn holds(&self, f: usize, group: Option<usize>) -> bool { let mut g = group; while let Some(i) = g { if i == f { return true; } g = self.frames[i].parent; } false }
    /// How many edges of frames there are between two.
    fn apart(&self, a: Option<usize>, b: Option<usize>) -> usize { (0..self.frames.len()).filter(|&f| self.holds(f, a) != self.holds(f, b)).count() }
    fn together(&self, row: &mut Vec<usize>, cells: &[Cell], key: &HashMap<usize, f32>) {
        // By its outermost frame, then by the next: what is of one never has another in the middle.
        let path = |i: usize| { let mut all = vec![]; let mut g = cells[i].group; while let Some(f) = g { all.push(f); g = self.frames[f].parent; } all.reverse(); all };
        let mean = |f: usize| { let all: Vec<f32> = row.iter().filter(|&&i| self.holds(f, cells[i].group)).map(|i| key[i]).collect(); all.iter().sum::<f32>() / all.len().max(1) as f32 };
        let means: HashMap<usize, f32> = (0..self.frames.len()).map(|f| (f, mean(f))).collect();
        let paths: HashMap<usize, Vec<usize>> = row.iter().map(|&i| (i, path(i))).collect();
        row.sort_by(|a, b| {
            let (p, q) = (&paths[a], &paths[b]);
            let same = p.iter().zip(q).take_while(|(x, y)| x == y).count();
            let of = |i: &usize, p: &[usize]| p.get(same).map_or((key[i], usize::MAX), |f| (means[f], *f));
            let (x, y) = (of(a, p), of(b, q));
            x.0.total_cmp(&y.0).then(x.1.cmp(&y.1))
        });
    }
}
struct Cell { layer: usize, wide: f32, deep: f32, real: bool, group: Option<usize>, at: f32 }

/// How many lines cross between each layer and the next.
fn crossings(rows: &[Vec<usize>], down: &[Vec<(usize, f32)>], place: &[usize]) -> usize {
    let mut place = place.to_vec();
    for row in rows { for (p, &i) in row.iter().enumerate() { place[i] = p; } }
    rows.iter().map(|row| {
        let all: Vec<(usize, usize)> = row.iter().flat_map(|&i| down[i].iter().map(move |j| (i, j.0))).map(|(a, b)| (place[a], place[b])).collect();
        all.iter().enumerate().map(|(k, a)| all[k + 1..].iter().filter(|b| (a.0 < b.0 && a.1 > b.1) || (a.0 > b.0 && a.1 < b.1)).count()).sum::<usize>()
    }).sum()
}

/// `-->`, `---`, `-.->`, `==>`, `--o`, `<-->`, `~~~`, with their words as `-->|words|` or `-- words -->`.
fn arrow(left: &mut &str) -> Option<Link> {
    let text = left.trim_start();
    let mut link = Link { a: 0, b: 0, label: vec![], dashed: false, thick: false, hidden: false, start: Tip::None, end: Tip::None, long: 1 };
    let tip = |c: char| match c { '>' | '<' => Tip::Arrow, 'x' => Tip::Cross, 'o' => Tip::Dot, _ => Tip::None };
    let mut rest = text;
    // `o--` and `x--` only before a line: otherwise they are letters.
    if let Some(c) = rest.chars().next().filter(|c| matches!(c, '<' | 'x' | 'o')) && rest[1..].starts_with(['-', '=']) { link.start = tip(c); rest = &rest[1..]; }
    let stem = rest.len() - rest.trim_start_matches(['-', '=', '.', '~']).len();
    if stem < 2 { return None; }
    let (mark, mut after) = rest.split_at(stem);
    let kind = |mark: &str, link: &mut Link| { link.dashed |= mark.contains('.'); link.thick |= mark.contains('='); link.hidden |= mark.starts_with('~'); };
    kind(mark, &mut link);
    let points = |c: char, after: &str| c == '>' || (matches!(c, 'x' | 'o') && !after[1..].starts_with(|c: char| c.is_alphanumeric()));
    let length = |mark: &str, tipped: bool| if mark.contains('.') { mark.matches('.').count() } else { mark.len().saturating_sub(if tipped { 1 } else { 2 }) }.clamp(1, 4);
    match after.chars().next() {
        Some(c) if points(c, after) => { link.end = tip(c); link.long = length(mark, true); after = &after[1..]; }
        // Two alone open some words that another line closes.
        _ if mark.len() == 2 && !mark.contains('~') => {
            let quoted = after.trim_start().strip_prefix('"').and_then(|q| q.find('"')).map_or(0, |q| after.len() - after.trim_start().len() + q + 2);
            let close = after[quoted..].find(["--", "==", ".-", "-."][..].iter().find(|m| after[quoted..].contains(**m)).copied()?)? + quoted;
            let words = &after[..close];
            let tail = &after[close..];
            let stem = tail.len() - tail.trim_start_matches(['-', '=', '.']).len();
            let (mark, end) = tail.split_at(stem);
            kind(mark, &mut link);
            link.label = wrap(words, SMALL, 130.0);
            after = end;
            match after.chars().next() { Some(c) if points(c, after) => { link.end = tip(c); link.long = length(mark, true); after = &after[1..]; } _ => link.long = length(mark, false) }
        }
        _ => link.long = length(mark, false),
    }
    if let Some(words) = after.trim_start().strip_prefix('|') { let end = words.find('|')?; link.label = wrap(&words[..end], SMALL, 130.0); after = &words[end + 1..]; }
    *left = after;
    Some(link)
}

#[cfg(test)]
mod tests {
    use crate::{Shape, Tip, read, tests::sound};
    fn at<'a>(d: &'a crate::Drawing, name: &str) -> &'a crate::Node { d.nodes.iter().find(|n| n.lines.join(" ") == name).unwrap_or_else(|| panic!("{name}: {:?}", d.nodes)) }
    #[test]
    fn a_decision_goes_down_and_its_words_stay() {
        let d = read("flowchart TD\n  A[Pedido] --> B{¿Hay stock?}\n  B -->|Sí| C([Enviar])\n  B -- No --> D[(Almacén)]\n  D -.-> B\n  C ==> E((Fin))").unwrap();
        sound(&d);
        assert_eq!((at(&d, "¿Hay stock?").shape, at(&d, "Enviar").shape, at(&d, "Almacén").shape, at(&d, "Fin").shape), (Shape::Diamond, Shape::Pill, Shape::Store, Shape::Circle));
        assert!(at(&d, "Pedido").y < at(&d, "¿Hay stock?").y && at(&d, "¿Hay stock?").y < at(&d, "Enviar").y);
        assert_eq!(d.edges.iter().map(|e| e.label.join(" ")).collect::<Vec<_>>(), ["", "Sí", "No", "", ""]);
        assert!(d.edges[3].dashed && d.edges[4].thick && d.edges.iter().all(|e| e.end == Tip::Arrow));
        // The one that goes back starts where it says.
        let (from, to) = (d.edges[3].points[0], *d.edges[3].points.last().unwrap());
        assert!(from.1 > to.1);
    }
    #[test]
    fn it_goes_where_it_says() {
        for (way, right, down) in [("LR", 1, 0), ("RL", -1, 0), ("TB", 0, 1), ("BT", 0, -1)] {
            let d = read(&format!("graph {way}; A[uno]-->B[dos]")).unwrap();
            sound(&d);
            let (a, b) = (at(&d, "uno"), at(&d, "dos"));
            let sign = |v: f32| if v.abs() < 1.0 { 0 } else { v.signum() as i32 };
            assert_eq!((sign(b.x + b.w / 2.0 - a.x - a.w / 2.0), sign(b.y + b.h / 2.0 - a.y - a.h / 2.0)), (right, down), "{way}");
        }
    }
    #[test]
    fn many_ways_of_writing_a_line() {
        let d = read("graph LR\n A & B --> C --o D\n C <--> E\n E ---|raya| F\n F --\"con (paréntesis)\"--> G[\"Uno (dos)\"]:::rojo\n G ~~~ H\n paso-1 --> paso-2;paso-2-->A\n classDef rojo fill:#f00\n H-->H").unwrap();
        sound(&d);
        assert_eq!(d.nodes.len(), 10);
        assert_eq!(d.edges[2].end, Tip::Dot);
        assert_eq!(d.edges[3].start, Tip::Arrow);
        assert_eq!((d.edges[4].end, d.edges[4].label.join(" ").as_str(), d.edges[5].label.join(" ").as_str()), (Tip::None, "raya", "con (paréntesis)"));
        assert_eq!(at(&d, "Uno (dos)").shape, Shape::Box);
    }
    #[test]
    fn frames_hold_what_is_theirs_and_nothing_else() {
        let d = read("flowchart TB\n U[Usuario] --> W\n subgraph web [La web]\n  W[Página] --> A[API]\n end\n subgraph datos\n  B[(Base)]\n  R[(Copia)]\n end\n A --> B\n A --> R\n A --> X[Correo]\n A --> Y[Pagos]").unwrap();
        sound(&d);
        assert_eq!(d.groups.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), ["La web", "datos"]);
        let inside = |g: &crate::Group, n: &crate::Node| n.x >= g.x && n.y >= g.y && n.x + n.w <= g.x + g.w && n.y + n.h <= g.y + g.h;
        let over = |g: &crate::Group, n: &crate::Node| !(n.x + n.w <= g.x || g.x + g.w <= n.x || n.y + n.h <= g.y || g.y + g.h <= n.y);
        for n in ["Base", "Copia"] { assert!(inside(&d.groups[1], at(&d, n))); }
        for n in ["Correo", "Pagos", "Usuario", "API"] { assert!(!over(&d.groups[1], at(&d, n)), "{n}"); }
    }
    #[test]
    fn a_big_one_is_laid_out_soon() {
        let mut text = String::from("graph TD\n");
        for i in 1..70 { text += &format!("N{}[Paso número {i}] --> N{i}\n", i / 3); if i % 7 == 0 { text += &format!("N{i} --> N{}\n", i / 2); } }
        let began = std::time::Instant::now();
        sound(&read(&text).unwrap());
        assert!(began.elapsed().as_millis() < 1500, "{:?}", began.elapsed());
    }
}
