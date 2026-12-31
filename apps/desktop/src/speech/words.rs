//! A line of an answer on the screen: its words with their styles, the links and files that can be pressed, the piece selected and,
//! while it is written, the words of the edge coming in. The text is shaped by GPUI and kept from frame to frame.
use bruh_ui::components::FOCUS;
use super::{pills, blocks::{self, Line}, pick::Pick, reveal::Wake, tip, webs::{self, Glow}};
use crate::{crew::avatar::Named, feel::tint, look::Look, math, names};
use gpui::*;
use std::{ops::Range, rc::Rc};

pub const MONO: &str = if cfg!(target_os = "windows") { "Consolas" } else { "Menlo" };

pub struct Words {
    line: Rc<Line>, pick: Entity<Pick>,
    /// Whose it is, and its place inside: what a selection is made of.
    key: SharedString, at: usize,
    wake: Wake,
    /// The font of code blocks, for the whole line.
    mono: bool,
    text: Option<StyledText>, runs: Vec<TextRun>,
    /// Where what is still coming begins, and how many letters the room of the formulas put before it.
    hidden: usize, grown: usize,
    /// The pixels of an em of its words, to set its formulas.
    em: f32,
    /// What a citation under the pointer does to its words.
    glow: Option<Glow>,
    /// The agents it names.
    named: Vec<Named>,
    /// The links that are pull requests, as they go now.
    pulls: Vec<Pull>,
}
/// The pill of a pull request: which link it is, where its number is, and its drawing and colour.
struct Pull { link: usize, whole: Range<usize>, number: Range<usize>, icon: &'static str, tone: Hsla, says: String }
impl Words {
    pub fn new(line: Rc<Line>, pick: Entity<Pick>, key: SharedString, at: usize) -> Words { Words { line, pick, key, at, wake: Wake::default(), mono: false, text: None, runs: vec![], hidden: usize::MAX, grown: 0, em: 0.0, glow: None, named: vec![], pulls: vec![] } }
    pub fn named(mut self, named: Vec<Named>) -> Words { self.named = named; self }
    /// How high its rows are, where the ones around it are of `high`.
    pub(super) fn row(&self, high: f32) -> f32 { if self.named.is_empty() { high } else { high.max(PILLED) } }
    /// The letters of its end are still coming.
    pub fn wake(mut self, wake: Wake) -> Words { self.wake = wake; self }
    /// The line is now this one, and `to` says where each place of the one before is in it.
    fn moved(&mut self, laid: Line, to: impl Fn(usize) -> usize) {
        // The letters that come are counted over the line as laid.
        if self.hidden != usize::MAX {
            let now = to(self.hidden);
            self.grown += laid.text[..now].chars().count().saturating_sub(self.line.text[..self.hidden].chars().count());
            self.hidden = now;
        }
        for n in &mut self.named { n.range = to(n.range.start)..to(n.range.end); }
        self.line = Rc::new(laid);
    }
    /// How settled the letter at a place of the text is.
    fn light(&self, at: usize) -> f32 {
        if at < self.hidden { return 1.0; }
        self.wake.light(self.line.text[..at].chars().count().saturating_sub(self.grown))
    }
}

fn icon_of(url: &str) -> &'static str {
    let end = url.rsplit(['.', '/', '\\']).next().unwrap_or("").to_lowercase();
    if url.ends_with('/') { return "folder"; }
    match end.as_str() { "png" | "jpg" | "jpeg" | "webp" | "gif" | "heic" | "svg" => "image", "mp3" | "wav" | "m4a" | "ogg" | "flac" => "music", "mp4" | "mov" | "webm" | "mkv" => "film", "md" | "txt" | "pdf" | "doc" | "docx" => "file-text",
        "rs" | "swift" | "js" | "ts" | "tsx" | "py" | "go" | "c" | "h" | "cpp" | "json" | "toml" | "yaml" | "yml" | "sh" | "html" | "css" => "file-code", _ => "file" }
}

/// The runs of a line: every place where a style, a link, the selection or the edge of what is coming begins or ends.
fn runs(line: &Line, base: &TextStyle, l: Look, chosen: &Range<usize>, hidden: usize, mono: bool, glow: Option<&Glow>, named: &[Named], pulls: &[Pull]) -> Vec<TextRun> {
    let mut cuts = vec![0, line.text.len()];
    for (r, _) in &line.marks { cuts.extend([r.start, r.end]); }
    for (r, _) in &line.links { cuts.extend([r.start, r.end]); }
    for (r, _) in &line.maths { cuts.extend([r.start, r.end]); }
    for c in &line.cites { cuts.extend([c.range.start, c.range.end]); if c.webs.len() > 1 { cuts.push(more(line, c)); } }
    for r in glow.iter().flat_map(|g| &g.lit) { cuts.extend([r.start, r.end]); }
    for n in named { cuts.extend([n.range.start, n.at().end, n.range.end]); }
    for p in pulls { cuts.extend([p.number.start, p.number.end]); }
    cuts.extend([chosen.start, chosen.end, hidden]);
    cuts.retain(|c| *c <= line.text.len() && line.text.is_char_boundary(*c));
    cuts.sort_unstable();
    cuts.dedup();
    cuts.windows(2).map(|w| {
        let (from, to) = (w[0], w[1]);
        let mark = line.marks.iter().find(|(r, _)| r.start <= from && r.end >= to).map(|(_, m)| *m).unwrap_or_default();
        let link = line.links.iter().find(|(r, _)| r.start <= from && r.end >= to);
        let mut font = base.font();
        // The room of a formula was measured with the font of the line: a bold space would be another width.
        let mark = if line.maths.iter().any(|(r, _)| r.start <= from && r.end >= to) { blocks::Mark { bold: false, italic: false, code: false, ..mark } } else { mark };
        if mark.code || mono { font.family = MONO.into(); }
        if mark.bold { font.weight = FontWeight::SEMIBOLD; }
        if named.iter().any(|n| n.range.start < from && n.range.end >= to) { font.weight = FontWeight::MEDIUM; }
        if mark.italic { font.style = FontStyle::Italic; }
        let pull = pulls.iter().find(|p| p.whole.start <= from && p.whole.end >= to);
        // Both stand on a ground of their own instead of over a line.
        let file = pull.is_some() || link.is_some_and(|(_, u)| blocks::file(u).is_some());
        // Of a pull request, its number: the title beside it is only read.
        if pull.map_or(file, |p| p.number.start <= from && p.number.end >= to) { font.weight = FontWeight::MEDIUM; }
        // What is code, and what opens a page, take the colour of the theme; a file has its ground and its logo.
        let own = if !mono && (mark.code || link.is_some_and(|_| !file)) { l.hue } else { base.color };
        let own = match pull { Some(p) if p.number.start <= from && p.number.end >= to => p.tone, _ => own };
        let cite = line.cites.iter().find(|c| c.range.start <= from && c.range.end >= to);
        let own = match cite { Some(c) => if c.webs.len() > 1 && from >= more(line, c) { l.faint } else { match glow { Some(g) if g.chip == Some(c.range.start) => tint(l.soft, l.ink, g.light), _ => l.soft } }, None => own };
        // While a citation is looked at, what it does not hold up steps back.
        let own = match glow { Some(g) if !g.lit.iter().any(|r| r.start <= from && r.end >= to) && cite.is_none_or(|c| g.chip != Some(c.range.start)) => own.opacity(g.rest), _ => own };
        // The face of an agent takes the place of its «@».
        let color = if from >= hidden || named.iter().any(|n| n.range.start == from) { own.opacity(0.0) } else { own };
        TextRun {
            len: to - from, font, color,
            background_color: if from >= chosen.start && to <= chosen.end { Some(l.ink.opacity(0.22)) } else { None },
            underline: (link.is_some() && !file && from < hidden).then_some(UnderlineStyle { thickness: px(1.0), color: Some(l.hue.opacity(0.5)), wavy: false }),
            strikethrough: mark.strike.then_some(StrikethroughStyle { thickness: px(1.0), color: Some(color) }),
        }
    }).collect()
}

/// Where the «+1» of a chip begins.
fn more(line: &Line, cite: &super::cites::Cite) -> usize { line.text[cite.range.clone()].rfind('+').map_or(cite.range.end, |i| cite.range.start + i) }

/// The line with other words in the place of some of its own, each in its order, and all it carries where it is now. It returns too
/// where a place of the line as read is in the line as laid.
fn opened(line: &Line, holes: Vec<(Range<usize>, String)>) -> (Line, impl Fn(usize) -> usize + use<>) {
    let mut out = Line { links: line.links.clone(), marks: line.marks.clone(), names: line.names.clone(), cites: line.cites.clone(), maths: line.maths.clone(), ..Line::default() };
    let (mut from, mut grown) = (0, vec![]);
    for (range, words) in holes {
        out.text.push_str(&line.text[from..range.start]);
        out.text.push_str(&words);
        grown.push((range.end, words.len() as isize - range.len() as isize));
        from = range.end;
    }
    out.text.push_str(&line.text[from..]);
    let to = move |at: usize| (at as isize + grown.iter().take_while(|(end, _)| *end <= at).map(|(_, more)| more).sum::<isize>()) as usize;
    for (range, _) in &mut out.marks { *range = to(range.start)..to(range.end); }
    for (range, _) in &mut out.links { *range = to(range.start)..to(range.end); }
    for (range, _) in &mut out.maths { *range = to(range.start)..to(range.end); }
    for range in &mut out.names { *range = to(range.start)..to(range.end); }
    for c in &mut out.cites { c.range = to(c.range.start)..to(c.range.end); c.claim = to(c.claim.start)..to(c.claim.end); }
    (out, to)
}
/// How high a row of words is with a pill in it.
pub const PILLED: f32 = 25.0;
/// Joins what is at its sides, without being seen. It is not copied.
pub const JOIN: char = '\u{2060}';
/// The longest name kept in one piece: a longer one goes on in the next row.
const NAME: usize = 28;
/// The room of the pill of each agent named: after its «@», where its face goes, and after its name. The spaces are of those that never
/// part a line and are not copied with it.
fn seats(text: &str, named: &[Named], before: usize, after: usize) -> Vec<(Range<usize>, String)> {
    named.iter().flat_map(|n| {
        let (from, to) = (n.at().end, n.range.end);
        let short = text[from..to].chars().count() <= NAME;
        // A space that does not part, and after a hyphen, where a line may be cut too, what joins without being seen.
        let gaps = text[from..to].char_indices().filter(move |_| short).filter_map(move |(at, c)| match c { ' ' => Some((from + at..from + at + 1, "\u{00A0}".to_owned())), '-' => Some((from + at + 1..from + at + 1, JOIN.to_string())), _ => None }).collect::<Vec<_>>();
        [(from..from, "\u{202F}".repeat(before))].into_iter().chain(gaps).chain([(to..to, "\u{202F}".repeat(after))])
    }).collect()
}

/// The line with the room of each formula made of spaces that never part it, as wide as its drawing. It returns too where
/// a place of the line as read is in the line as laid.
fn lay(line: &Line, size: f32, space: f32, thin: f32) -> (Line, impl Fn(usize) -> usize + use<>) {
    let holes = line.maths.iter().map(|(range, formula)| {
        let wide = math::set(&formula.tex, false).map_or(0.0, |f| f.width * size) + 1.0;
        let whole = (wide / space).floor() as usize;
        let rest = ((wide - whole as f32 * space) / thin).ceil() as usize;
        (range.clone(), "\u{00A0}".repeat(whole) + &"\u{202F}".repeat(rest.max((whole == 0) as usize)))
    }).collect();
    opened(line, holes)
}

/// Where each visual piece of a range is, to light it and to press it.
pub fn spots(layout: &TextLayout, range: &Range<usize>, text: &str) -> Vec<Bounds<Pixels>> {
    let height = layout.line_height();
    let mut found: Vec<Bounds<Pixels>> = vec![];
    let mut at = range.start;
    for c in text[range.clone()].chars() {
        let next = at + c.len_utf8();
        if let (Some(a), Some(b)) = (layout.position_for_index(at), layout.position_for_index(next)) {
            // Where a line wraps, its first letter is asked for at the end of the row before.
            let one = if b.y > a.y { Bounds::from_corners(point(layout.bounds().left().min(b.x), b.y), point(b.x, b.y + height)) } else { Bounds::from_corners(a, point(b.x, a.y + height)) };
            match found.last_mut() { Some(last) if last.origin.y == one.origin.y => *last = last.union(&one), _ => found.push(one) }
        }
        at = next;
    }
    found
}

/// The taller line height a line needs when one of its inline formulas rises above or below the baseline.
pub(super) fn line_height(line: &Line, em: f32, high: f32, window: &mut Window) -> Option<f32> {
    if line.maths.is_empty() { return None; }
    let font = window.text_style().font();
    let id = window.text_system().resolve_font(&font);
    let (up, down) = (f32::from(window.text_system().ascent(id, px(em))), f32::from(window.text_system().descent(id, px(em))).abs());
    let size = em * math::INLINE;
    let above = (high - up - down) / 2.0 + up;
    let more = line.maths.iter().filter_map(|(_, m)| math::set(&m.tex, false)).fold(0.0f32, |most, f| most.max(f.height * size - above).max(f.depth * size - (high - above)));
    (more > 0.5).then(|| (high + 2.0 * more).ceil())
}

impl Element for Words {
    type RequestLayoutState = ();
    /// The words, the links, what is named in code and is in the project, and the chips of what it cites.
    type PrepaintState = (Hitbox, Vec<(Hitbox, usize)>, Vec<(Vec<Hitbox>, Range<usize>, names::Found)>, Vec<Vec<Hitbox>>);
    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }
    fn request_layout(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let l = Look::of(cx);
        let mut base = window.text_style();
        // What has not settled is painted letter by letter.
        if self.wake.start() != usize::MAX { self.hidden = self.line.text.char_indices().nth(self.wake.start()).map(|(i, _)| i).unwrap_or(usize::MAX); }
        let mut taller = None;
        let rem = window.rem_size();
        let em = f32::from(base.font_size.to_pixels(rem));
        let (font, ink) = (base.font(), base.color);
        let advance = |space: &str, window: &mut Window| {
            let run = TextRun { len: space.len() * 8, font: font.clone(), color: ink, background_color: None, underline: None, strikethrough: None };
            f32::from(window.text_system().shape_line(space.repeat(8).into(), px(em), &[run], None).width) / 8.0
        };
        if !self.named.is_empty() {
            let (thin, sign, (before, after)) = (advance("\u{202F}", window).max(1.0), advance("@", window), Named::room());
            let (laid, to) = opened(&self.line, seats(&self.line.text, &self.named, ((before - sign).max(0.0) / thin).ceil() as usize, (after / thin).ceil() as usize));
            self.moved(laid, to);
            // The rows of what the user wrote are close: with a pill in one, they open.
            if f32::from(base.line_height_in_pixels(rem)) < PILLED && em >= 13.5 { let line_height = DefiniteLength::from(px(PILLED)); base.line_height = line_height; taller = Some(TextStyleRefinement { line_height: Some(line_height), ..Default::default() }); }
        }
        if !self.line.maths.is_empty() {
            self.em = em;
            let (space, thin) = (advance("\u{00A0}", window).max(1.0), advance("\u{202F}", window).max(1.0));
            let size = em * math::INLINE;
            let (laid, to) = lay(&self.line, size, space, thin);
            self.moved(laid, to);
            // A formula higher than the line opens it.
            let high = f32::from(base.line_height_in_pixels(rem));
            if let Some(tall) = line_height(&self.line, em, high, window) { let line_height = DefiniteLength::from(px(tall)); base.line_height = line_height; taller = Some(TextStyleRefinement { line_height: Some(line_height), ..Default::default() }); }
        }
        self.pulls = self.line.links.iter().enumerate().filter_map(|(link, (whole, url))| {
            let at = bruh_core::pulls::refs::of_url(url)?;
            let found = crate::pulls::known::look(&at, cx);
            let (icon, tone) = crate::pulls::known::sign(found.as_ref(), &l);
            let says = format!("{} #{}{}", at.0.slug(), at.1, found.filter(|g| !g.title.is_empty()).map(|g| format!(" · {}", g.title)).unwrap_or_default());
            Some(Pull { link, whole: whole.clone(), number: pills::number(&self.line.text, whole).unwrap_or(whole.start..whole.start), icon, tone, says })
        }).collect();
        let text = &self.line.text;
        let chosen = self.pick.read(cx).range(&self.key, self.at, text.len());
        self.glow = webs::glow(&self.key, self.at, &self.line, window, cx);
        self.runs = runs(&self.line, &base, l, &chosen, self.hidden, self.mono, self.glow.as_ref(), &self.named, &self.pulls);
        let mut styled = StyledText::new(text.clone()).with_runs(self.runs.clone());
        let (layout, ()) = window.with_text_style(taller, |window| styled.request_layout(id, inspector, window, cx));
        self.text = Some(styled);
        (layout, ())
    }
    fn prepaint(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, bounds: Bounds<Pixels>, state: &mut (), window: &mut Window, cx: &mut App) -> Self::PrepaintState {
        let styled = self.text.as_mut().unwrap();
        styled.prepaint(id, inspector, bounds, state, window, cx);
        let layout = styled.layout().clone();
        let words = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let mut all = vec![];
        for (n, (range, _)) in self.line.links.iter().enumerate() { for spot in spots(&layout, range, &self.line.text) { all.push((window.insert_hitbox(spot.dilate(px(1.0)), HitboxBehavior::Normal), n)); } }
        let mut named = vec![];
        if !self.mono {
            for (range, _) in self.line.marks.iter().filter(|(r, m)| m.code && r.end <= self.hidden && !self.line.links.iter().any(|(l, _)| l.start < r.end && r.start < l.end)) {
                let Some(found) = names::find(&self.line.text[range.clone()], cx) else { continue };
                // With the room of its logo, which is pressed too.
                let from = self.line.names.iter().find(|n| n.end == range.end).map_or(range.start, |n| n.start);
                let hits = spots(&layout, &(from..range.end), &self.line.text).into_iter().map(|spot| window.insert_hitbox(spot.dilate(px(1.0)), HitboxBehavior::Normal)).collect();
                named.push((hits, range.clone(), found));
            }
        }
        let chips = self.line.cites.iter().map(|c| spots(&layout, &c.range, &self.line.text).into_iter().map(|spot| window.insert_hitbox(spot.dilate(px(1.0)), HitboxBehavior::Normal)).collect()).collect();
        (words, all, named, chips)
    }
    fn paint(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, bounds: Bounds<Pixels>, state: &mut (), hits: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        let l = Look::of(cx);
        let mut styled = self.text.take().unwrap();
        let layout = styled.layout().clone();
        let view = window.current_view();
        let (words, hits, named, chips) = hits;
        window.set_cursor_style(CursorStyle::IBeam, words);
        let text = &self.line.text;
        let lit = |range: &Range<usize>| self.light(range.start);
        if !self.mono {
            for (range, _) in self.line.marks.iter().filter(|(r, m)| m.code && lit(r) > 0.0 && !self.line.links.iter().any(|(l, _)| l.start < r.end && r.start < l.end)) {
                // Lower than the line, so two rows of code do not touch.
                // The room of the logo is of the letter of the text, and stands on the same ground.
                let from = self.line.names.iter().find(|n| n.end == range.end).map_or(range.start, |n| n.start);
                let shown = lit(range);
                for spot in spots(&layout, &(from..range.end), text) {
                    let high = (f32::from(spot.size.height) - 3.0).max(1.0);
                    let at = Bounds::new(point(spot.origin.x - px(3.0), spot.origin.y + px(1.5)), size(spot.size.width + px(6.0), px(high)));
                    // What opens says so under the pointer, whole even when it goes on in another row.
                    let hot = named.iter().any(|(hits, r, _)| r == range && hits.iter().any(|h| h.is_hovered(window)));
                    window.paint_quad(quad(at, px(5.0), l.hue.opacity(shown * if hot { 0.24 } else { 0.11 }), px(if hot { 1.0 } else { 0.0 }), l.hue.opacity(0.55), BorderStyle::Solid));
                }
            }
        }
        for range in self.line.names.iter().filter(|r| lit(r) > 0.5) {
            let first = range.start..range.start + text[range.start..].chars().next().map_or(0, char::len_utf8);
            if let Some(at) = spots(&layout, &first, text).first().map(|b| b.origin) {
                let path = text[range.clone()].trim_start_matches(['\u{202F}', '\u{00A0}']).to_owned();
                let spot = point(at.x + px(0.5), at.y + (layout.line_height() - px(13.0)) / 2.0);
                if !crate::speech::brand::stamp(bruh_core::files::bare(&path), spot, 13.0, window, cx) {
                    let _ = window.paint_svg(Bounds::new(spot, size(px(13.0), px(13.0))), crate::symbols::path("folder"), None, TransformationMatrix::unit(), l.hue, cx);
                }
            }
        }
        for (hits, range, found) in named.iter() {
            let code = text[range.clone()].to_owned();
            for hit in hits {
                if hit.is_hovered(window) { window.set_cursor_style(CursorStyle::PointingHand, hit); }
                tip::over_words(hit, &format!("name {code}"), names::says(found), window, cx);
                let (over, code, found, pick) = (hit.clone(), code.clone(), found.clone(), self.pick.clone());
                let (again, said, what) = (hit.clone(), code.clone(), found.clone());
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && over.is_hovered(window) && pick.read(cx).selected().is_none() { names::go(&code, &found, e.position, false, window, cx); });
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Right && again.is_hovered(window) { cx.stop_propagation(); names::go(&said, &what, e.position, true, window, cx); });
            }
        }
        // What a citation holds up, lit while it is looked at.
        if let Some(glow) = &self.glow {
            for range in &glow.lit { for spot in spots(&layout, range, text) {
                let at = Bounds::new(point(spot.origin.x - px(2.0), spot.origin.y + px(1.0)), size(spot.size.width + px(4.0), px((f32::from(spot.size.height) - 2.0).max(1.0))));
                window.paint_quad(fill(at, l.hue.opacity(0.15 * glow.light)).corner_radii(px(4.0)));
            } }
        }
        // The pages it cites: a quiet chip with the icon of the site, that lights up with its sentence.
        for (cite, hits) in self.line.cites.iter().zip(chips.iter()) {
            let shown = lit(&cite.range);
            if shown <= 0.0 { continue; }
            let first = cite.range.start..cite.range.start + text[cite.range.start..].chars().next().map_or(0, char::len_utf8);
            if let Some(at) = spots(&layout, &first, text).first().map(|b| b.origin) { webs::chip(hits, &self.key, self.at, cite, at, layout.line_height(), shown, window, cx); }
            webs::over_chip(hits, &self.key, self.at, cite, text, window, cx);
            for hit in hits {
                let (hit, url, pick) = (hit.clone(), cite.webs[0].url.clone(), self.pick.clone());
                let (again, same) = (hit.clone(), url.clone());
                window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hit.is_hovered(window) && pick.read(cx).selected().is_none() { webs::close(cx); crate::cards::go(&url, None, window, cx); });
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Right && again.is_hovered(window) { cx.stop_propagation(); webs::close(cx); crate::cards::go(&same, Some(e.position), window, cx); });
            }
        }
        // The files stand on a soft ground, that answers to the pointer.
        for (hit, n) in hits.iter() {
            let (range, url) = &self.line.links[*n];
            let (hot, file) = (hit.is_hovered(window), blocks::file(url));
            let pull = self.pulls.iter().find(|p| p.link == *n);
            // What has not come yet has no ground waiting for it.
            if range.start >= self.hidden && pull.is_some() && lit(range) <= 0.0 { continue; }
            // Lit, a link of any kind takes the accent of the theme; at rest only a file has a flat borderless pill matching code chips.
            let accent = pull.map_or(l.hue, |p| p.tone);
            let ground = if let Some(p) = pull { Some((p.tone.opacity(if hot { 0.24 } else { 0.13 }), px(0.0), p.tone.opacity(0.0))) } else if hot { Some((accent.opacity(0.24), px(1.0), accent.opacity(0.55))) } else { file.map(|_| (l.hue.opacity(0.11), px(0.0), l.hue.opacity(0.0))) };
            if let Some((fill, width, rim)) = ground {
                // Keep the pill inset from the line box (same height as inline code chips) so sibling chips match and adjacent lines never touch.
                let high = (f32::from(hit.bounds.size.height) - 5.0).max(1.0);
                let pill = Bounds::new(point(hit.bounds.origin.x, hit.bounds.origin.y + px(2.5)), size(hit.bounds.size.width, px(high)));
                window.paint_quad(quad(pill, px(5.0), fill, width, rim, BorderStyle::Solid));
            }
            if let Some(p) = pull && let Some(at) = spots(&layout, &(range.start..range.start + text[range.start..].chars().next().map_or(0, char::len_utf8)), text).first().map(|b| b.origin) {
                let spot = point(at.x + px(3.0), at.y + (layout.line_height() - px(13.0)) / 2.0);
                let _ = window.paint_svg(Bounds::new(spot, size(px(13.0), px(13.0))), crate::symbols::path(p.icon), None, TransformationMatrix::unit(), p.tone, cx);
            }
            if file.is_some() {
                if let Some(at) = spots(&layout, &(range.start..range.start + self.line.text[range.start..].chars().next().map_or(0, char::len_utf8)), &self.line.text).first().map(|b| b.origin) {
                    let path = blocks::file(url).unwrap_or(url).split('#').next().unwrap_or(url).to_owned();
                    let side = px(11.0);
                    let origin = point(at.x + px(4.0), at.y + (layout.line_height() - side) / 2.0);
                    // A document carries its own sheet, as in the row of sources; the rest, the line icon of what it is.
                    let logo = crate::speech::brand::stamp(&path, point(at.x + px(3.0), at.y + (layout.line_height() - px(13.0)) / 2.0), 13.0, window, cx);
                    let sheet = logo || crate::cards::files::stamp(std::path::Path::new(&path), point(at.x + px(3.0), at.y + (layout.line_height() - px(13.0)) / 2.0), 13.0, window, cx);
                    if !sheet { let _ = window.paint_svg(Bounds::new(origin, size(side, side)), crate::symbols::path(icon_of(url)), None, TransformationMatrix::unit(), l.soft, cx); }
                }
            }
            if hot { window.set_cursor_style(CursorStyle::PointingHand, hit); }
            if url.starts_with("file://") && url.contains('#') { webs::rest_on(&self.key, url, hit, window); }
            match pull { Some(p) => tip::over_words(hit, &format!("pull {url}"), p.says.clone(), window, cx), None => tip::over_hit(hit, url, window, cx) }
            let asked = (hit.clone(), url.clone());
            let (hit, url, pick) = (hit.clone(), url.clone(), self.pick.clone());
            // Releasing a drag over a link selects, it does not open.
            window.on_mouse_event(move |e: &MouseUpEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Left && hit.is_hovered(window) && pick.read(cx).selected().is_none() { crate::cards::go(&url, None, window, cx); });
            // The other button asks what can be done with it, before the message under it does.
            let (hit, url) = asked;
            window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| if phase == DispatchPhase::Bubble && e.button == MouseButton::Right && hit.is_hovered(window) { cx.stop_propagation(); crate::cards::go(&url, Some(e.position), window, cx); });
        }
        for one in &self.named { let shown = lit(&one.range); if shown > 0.0 { one.paint(&spots(&layout, &one.range, text), shown, window, cx); } }
        styled.paint(id, inspector, bounds, state, &mut (), window, cx);
        if self.hidden < self.line.text.len() { self.letters(&layout, bounds, window); }
        self.formulas(&layout, window, cx);
        // Selecting. Each line answers for itself: the lowest one above the pointer is where the selection ends.
        let pick = self.pick.clone();
        if pick.read(cx).key == self.key { let (at, line) = (self.at, self.line.clone()); pick.update(cx, |p, _| { p.keep(at, &line.text); p.holds(at, line.maths.iter().map(|(r, m)| (r.clone(), m.source.clone()))); }); }
        let (key, at, len, line) = (self.key.clone(), self.at, self.line.text.len(), self.line.clone());
        let (l1, l2) = (layout.clone(), layout);
        let down = (pick.clone(), key.clone(), line);
        let under = words.clone();
        window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
            // Not through what lies over the words, as the card to answer them.
            if phase != DispatchPhase::Bubble || e.button != MouseButton::Left || !under.is_hovered(window) { return; }
            let (pick, key, line) = &down;
            let ix = l1.index_for_position(e.position).unwrap_or_else(|i| i).min(len);
            pick.update(cx, |p, _| { p.begin(key.clone(), at, ix, e.click_count, &line.text); p.holds(at, line.maths.iter().map(|(r, m)| (r.clone(), m.source.clone()))); });
            cx.notify(view);
        });
        let up = (pick.clone(), key.clone());
        window.on_mouse_event(move |e: &MouseUpEvent, phase, _, cx| {
            if phase != DispatchPhase::Capture || e.button != MouseButton::Left { return; }
            let (pick, key) = &up;
            let p = pick.read(cx);
            if !p.dragging || p.key != *key { return; }
            // The card to answer comes with a real selection, not with a click.
            let card = p.selected().is_some_and(|t| t.chars().count() > 1).then_some(e.position);
            pick.update(cx, |p, _| { p.dragging = false; p.popup = card; });
            cx.notify(view);
        });
        window.on_mouse_event(move |e: &MouseMoveEvent, phase, _, cx| {
            if phase != DispatchPhase::Capture || e.pressed_button != Some(MouseButton::Left) { return; }
            let p = pick.read(cx);
            if !p.dragging || p.key != key || (e.position.y < bounds.top() && at != 0) { return; }
            let ix = if e.position.y < bounds.top() { 0 } else { l2.index_for_position(e.position).unwrap_or_else(|i| i).min(len) };
            if p.head != (at, ix) { pick.update(cx, |p, _| p.head = (at, ix)); cx.notify(view); }
        });
    }
}

impl Words {
    /// Each formula on the baseline of the row where its room fell.
    fn formulas(&self, layout: &TextLayout, window: &mut Window, cx: &App) {
        let Some(row) = layout.line_layouts().first().cloned() else { return };
        let (up, down) = (row.unwrapped_layout.ascent, row.unwrapped_layout.descent);
        let base = (layout.line_height() - up - down) / 2.0 + up;
        let color = window.text_style().color;
        let size = self.em * math::INLINE;
        for (range, formula) in &self.line.maths {
            let Some(set) = math::set(&formula.tex, false) else { continue };
            let Some(spot) = spots(layout, range, &self.line.text).into_iter().max_by(|a, b| a.size.width.partial_cmp(&b.size.width).unwrap_or(std::cmp::Ordering::Equal)) else { continue };
            let light = self.light(range.start);
            if light <= 0.0 { continue; }
            let left = spot.origin.x + (spot.size.width - px(set.width * size)) / 2.0;
            math::paint(&set, point(left, spot.origin.y + base), size, color.opacity(light), window, cx);
        }
    }
    /// The words that are coming: each out of focus and three points low, until it settles in its place and in its colour.
    fn letters(&self, layout: &TextLayout, bounds: Bounds<Pixels>, window: &mut Window) {
        let (text, from) = (&self.line.text, self.hidden);
        let height = layout.line_height();
        let plain = window.text_style().color;
        let Some(line) = layout.line_layouts().first().cloned() else { return };
        let one = &line.unwrapped_layout;
        let base = (height - one.ascent - one.descent) / 2.0 + one.ascent;
        let first = text[..from].chars().count().saturating_sub(self.grown);
        let (mut row, mut left) = (0usize, px(0.0));
        let mut boundaries = line.wrap_boundaries.iter().peekable();
        // Its own colour, that `runs` left without light.
        let own = |at: usize| { let mut end = 0; self.runs.iter().find(|r| { end += r.len; at < end }).map_or(plain, |r| Hsla { a: plain.a, ..r.color }) };
        for (run_ix, run) in one.runs.iter().enumerate() {
            for (glyph_ix, glyph) in run.glyphs.iter().enumerate() {
                if boundaries.peek().is_some_and(|b| b.run_ix == run_ix && b.glyph_ix == glyph_ix) { boundaries.next(); row += 1; left = glyph.position.x; }
                if glyph.index < from { continue; }
                let light = self.wake.light(first + text[from..glyph.index].chars().count());
                if light <= 0.0 { continue; }
                let origin = point(bounds.left() + glyph.position.x - left, bounds.top() + height * row as f32 + base + px(3.0 * (1.0 - light)));
                if glyph.is_emoji { if light > 0.5 { let _ = window.paint_emoji(origin, run.font_id, glyph.id, one.font_size); } continue; }
                let color = own(glyph.index);
                let soft = 2.6 * (1.0 - light);
                if soft < 0.25 { let _ = window.paint_glyph(origin, run.font_id, glyph.id, one.font_size, color.opacity(light)); continue; }
                for (x, y, weight) in FOCUS { let _ = window.paint_glyph(origin + point(px(x * soft), px(y * soft)), run.font_id, glyph.id, one.font_size, color.opacity(light * weight)); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::blocks::{CHIP, Line, NAME_CHIP}, opened};
    #[test]
    fn what_a_line_carries_moves_with_the_room_of_a_pill() {
        let line = Line { text: "di a @ana sol que #2".into(), links: vec![(18..20, "u".into())], ..Line::default() };
        let (laid, to) = opened(&line, vec![(6..6, "\u{202F}\u{202F}".into()), (9..10, "\u{00A0}".into()), (13..13, "\u{202F}".into())]);
        assert_eq!(&laid.text[laid.links[0].0.clone()], "#2");
        assert_eq!(&laid.text[to(5)..to(13)], "@\u{202F}\u{202F}ana\u{00A0}sol\u{202F}");
        // Copied, it is what was written.
        assert_eq!(laid.text.replace(CHIP, "").replace(NAME_CHIP, "").replace('\u{202F}', "").replace('\u{00A0}', " "), line.text);
    }
}
