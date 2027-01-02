//! The five-by-five matrix of what is at work. There is one matrix, with one gradient that crosses it on the diagonal; what a
//! turn, a helper or a job is doing only chooses which of its dots are there and their colour, and they change into the next.
use bruh_ui::beat::{pace, turn};
use crate::feel::{ease_in_out, mix, tint};
use bruh_core::{desk::{Live, State}, model::{Kind, Step}};
use gpui::*;
use std::{f32::consts::TAU, time::Instant};

/// How long a dot takes to come or go, and how much later the last diagonal starts than the first.
const TURN: f32 = 0.26;
const TRAIL: f32 = 0.18;
/// The room of a dot and the dot itself. There is one size everywhere, the one of the words it goes beside.
const SIDE: f32 = 2.5;
const DOT: f32 = 1.65;

/// The seconds the gradient takes, the same as the shine of the words beside it.
const CROSS: f64 = 1.9;
/// How many diagonals the gradient has: more than the nine of the matrix, so what is seen goes from full to pale and not in stripes.
const LONG: f32 = 14.0;
/// The last corner is at its fullest as the shine enters the words: the light goes on from the dots to the line.
const LEAD: f32 = 5.2;
/// What is left of a dot at the pale end. The dots are small: with less, the whole form is lost for a moment in each turn.
const PALE: f32 = 0.55;

/// The forms of the matrix, plain and solid: they are told apart by their weight, not read as drawings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Shape {
    /// Thinking or getting ready: the whole matrix.
    #[default]
    Thinking,
    /// Reading files, documents or the screen: three bars.
    Reading,
    /// Searching the project or the web: a ring.
    Searching,
    /// Writing the answer, editing or drawing: a wedge.
    Making,
    /// Commands, builds and tests, also the ones in the background: a chequer.
    Running,
    /// Tools, connectors and other agents: four blocks.
    Helping,
    /// Waiting for the person: a diamond.
    Waiting,
    /// Making the context smaller: an hourglass, tight in the middle.
    Packing,
}

impl Shape {
    /// The dots that are there, a row in each number.
    const fn rows(self) -> [u8; 5] {
        match self {
            Self::Thinking => [0b11111, 0b11111, 0b11111, 0b11111, 0b11111],
            Self::Reading => [0b11111, 0b00000, 0b11111, 0b00000, 0b11111],
            Self::Searching => [0b01110, 0b10001, 0b10001, 0b10001, 0b01110],
            Self::Making => [0b11111, 0b11111, 0b01110, 0b01110, 0b00100],
            Self::Running => [0b10101, 0b01010, 0b10101, 0b01010, 0b10101],
            Self::Helping => [0b11011, 0b11011, 0b00000, 0b11011, 0b11011],
            Self::Waiting => [0b00100, 0b01110, 0b11111, 0b01110, 0b00100],
            Self::Packing => [0b11111, 0b01110, 0b00100, 0b01110, 0b11111],
        }
    }
    fn has(self, row: usize, col: usize) -> bool { self.rows()[row] >> (4 - col) & 1 == 1 }
    /// Its colour at the full end and at the pale one. Over a dark ground they shine; over a light one they are deeper.
    fn hues(self, dark: bool) -> [Hsla; 2] {
        let (over_dark, over_light) = match self {
            Self::Thinking => ([0xa78bfa, 0xf0abfc], [0x7c3aed, 0xc084fc]),
            Self::Reading => ([0x2dd4bf, 0xa7f3d0], [0x0d9488, 0x5ec9a8]),
            Self::Searching => ([0xa3e635, 0xfde68a], [0x5a9a0a, 0xb5c93a]),
            Self::Making => ([0xf472b6, 0xfda4af], [0xdb2777, 0xf78fb3]),
            Self::Running => ([0xfb7a5c, 0xfdba74], [0xe2502f, 0xf9a05a]),
            Self::Helping => ([0xe879f9, 0xc4b5fd], [0xb026d3, 0x9f8cf5]),
            Self::Waiting => ([0xfbbf24, 0xfde68a], [0xc98200, 0xf2c14b]),
            Self::Packing => ([0xb4b0d8, 0xe4dff5], [0x6f6a99, 0xb3aecf]),
        };
        (if dark { over_dark } else { over_light }).map(|c| rgb(c).into())
    }

    /// What a step at work looks like.
    pub fn from_step(step: &Step) -> Self {
        if matches!(step.kind, Kind::Thinking | Kind::Note) { return Self::Thinking; }
        if !step.webs.is_empty() { return Self::Searching; }
        match step.tool.to_lowercase().as_str() {
            "bash" | "powershell" | "shell" | "exec_command" | "run_command" | "terminal"
                | "commandexecution" | "run_shell_command" | "run_terminal_cmd" | "run_terminal_command" => Self::Running,
            "read" | "list_dir" | "list_directory" | "list_files" | "ls" | "imageview" | "view_file"
                | "read_file" | "show_files" | "doc_read" | "doc_page" | "look_at_screen" | "read_screen"
                | "read_canvas" | "look_design" | "whats_in_front" => Self::Reading,
            "glob" | "grep" | "grep_search" | "find_by_name" | "search_files" | "doc_search" | "places_search"
                | "websearch" | "webfetch" | "web_fetch" | "web_search" | "search_web" | "read_url_content"
                | "read_page" | "search_site" | "find_media" | "find_images" | "find_papers" | "find_similar"
                | "search_science" | "get_papers" | "web_open" | "web_look" | "web_read" | "web_click"
                | "web_type" | "web_scroll" | "web_console" | "web_comments" => Self::Searching,
            "edit" | "multiedit" | "notebookedit" | "edit_file" | "write" | "write_to_file" | "write_file"
                | "search_replace" | "replace_file_content" | "multi_replace_file_content" | "apply_patch"
                | "filechange" | "change_setting" | "imagegeneration" | "generate_image" | "make_figure"
                | "add_design" | "edit_design" | "arrange_canvas" | "add_media" | "make_art" | "type_text" | "write_on_screen" => Self::Making,
            "ask_user" | "request_secret" => Self::Waiting,
            _ => match step.kind {
                Kind::Command => Self::Running,
                Kind::Edit => Self::Making,
                Kind::Thinking | Kind::Note => Self::Thinking,
                Kind::Tool => match Self::from_doing(&step.title) { Self::Thinking => Self::Helping, other => other },
            },
        }
    }

    /// What a line that says what is being done looks like. The first that matches wins.
    pub fn from_doing(text: &str) -> Self {
        const SAID: [(Shape, &[&str]); 7] = [
            (Shape::Waiting, &["esperando", "permiso", "waiting", "approval"]),
            (Shape::Packing, &["compactando", "compacting"]),
            (Shape::Searching, &["internet", "web", "página", "pagina", "sitio", "url", "busc", "search", "grep", "find"]),
            (Shape::Reading, &["ley", "revis", "mir", "read", "inspect"]),
            (Shape::Making, &["edit", "aplic", "cambi", "patch", "corrig", "contest", "escrib", "writing", "redact"]),
            (Shape::Running, &["ejecut", "compil", "prueb", "comando", "test", "build", "cargo", "npm", "swift"]),
            (Shape::Making, &["crea", "genera", "imagen", "diseñ", "design"]),
        ];
        const HELP: [&str; 7] = ["herramient", "conector", "agente", "skill", "tool", "ordenador", "app"];
        let text = text.to_lowercase();
        let says = |words: &[&str]| words.iter().any(|w| text.contains(w));
        SAID.iter().find(|(_, words)| says(words)).map(|s| s.0).unwrap_or(if says(&HELP) { Self::Helping } else { Self::Thinking })
    }

    /// What a turn looks like, from its steps, its draft and the line that says what it does.
    pub fn from_activity(steps: &[Step], draft: &str, doing: &str, compacting: bool, asking: bool) -> Self {
        if asking { return Self::Waiting; }
        if compacting { return Self::Packing; }
        if let Some(step) = steps.iter().rev().find(|s| s.running) { return Self::from_step(step); }
        match Self::from_doing(doing) {
            Self::Thinking if !draft.is_empty() => Self::Making,
            other => other,
        }
    }

    /// Resolves the live shape for an active `desk::Live` turn.
    pub fn from_live(live: &Live, doing: &str, asking: bool) -> Self {
        let caption = if doing.trim().is_empty() { live.doing() } else { doing };
        Self::from_activity(&live.steps, &live.draft, caption, live.compacting, asking)
    }

    /// Resolves the live shape for a conversation from the shared desk state.
    pub fn from_chat(state: &State, id: &str) -> Self {
        let asking = state.approvals.iter().any(|a| a.chat == id);
        if let Some(live) = state.live.get(id) {
            let todo = state.todos.get(id)
                .and_then(|list| list.iter().find(|t| t.state == bruh_core::todo::Stage::Doing))
                .map(|t| t.text.as_str())
                .unwrap_or("");
            return Self::from_live(live, todo, asking);
        }
        if let Some(helper) = state.crew.helpers.of(id).iter().find(|h| h.working()) {
            return Self::from_activity(&helper.steps, &helper.draft, &helper.doing(), false, asking);
        }
        if let Some(run) = state.crew.live.values().find(|r| r.task.talk.as_deref() == Some(id)) {
            return Self::from_activity(&run.steps, &run.draft, run.activity(), false, asking);
        }
        if asking { Self::Waiting } else { Self::Thinking }
    }
}

/// How much of a dot is there, and its two colours.
#[derive(Clone, Copy)]
struct Dot { there: f32, hues: [Hsla; 2] }

/// The dots of a matrix. A change starts from what is seen, so another one can cut it short.
struct Dots { shape: Shape, from: Option<([Dot; 25], Instant)> }
impl Dots {
    fn new(shape: Shape) -> Dots { Dots { shape, from: None } }
    fn moving(&self, now: Instant) -> bool { self.from.is_some_and(|(_, at)| (now - at).as_secs_f32() < TURN + TRAIL) }
    /// They change from the first corner to the last, the way the gradient goes.
    fn dot(&self, now: Instant, row: usize, col: usize, dark: bool) -> Dot {
        let (there, hues) = (if self.shape.has(row, col) { 1.0 } else { 0.0 }, self.shape.hues(dark));
        let Some((from, at)) = &self.from else { return Dot { there, hues } };
        let (was, late) = (from[row * 5 + col], TRAIL * (row + col) as f32 / 8.0);
        let share = ease_in_out((((now - *at).as_secs_f32() - late) / TURN).clamp(0.0, 1.0));
        Dot { there: mix(was.there, there, share), hues: [0, 1].map(|n| tint(was.hues[n], hues[n], share)) }
    }
    fn to(&mut self, shape: Shape, now: Instant, dark: bool, still: bool) {
        if self.shape == shape { return; }
        let from = (!still).then(|| (std::array::from_fn(|n| self.dot(now, n / 5, n % 5, dark)), now));
        *self = Dots { shape, from };
    }
}

/// How full the gradient is at a diagonal: 1 at its colour, 0 at the pale end. With no turn it rests, full at the first corner.
fn wave(turn: Option<f32>, diagonal: usize) -> f32 {
    let d = diagonal as f32;
    0.5 + 0.5 * (TAU * turn.map_or(d / LONG, |t| t - (d - LEAD) / LONG)).cos()
}

/// The matrix, beside words in `ink`. It goes from one form to the next under the same `id`.
pub fn dots(id: impl Into<ElementId>, ink: Hsla, shape: Shape) -> Matrix { Matrix { id: id.into(), dark: ink.l > 0.5, shape, scale: 1.0 } }
#[derive(IntoElement)]
pub struct Matrix { id: ElementId, dark: bool, shape: Shape, scale: f32 }
impl Matrix {
    /// On a ground of its own, with no words beside it to be as tall as.
    pub fn scaled(mut self, scale: f32) -> Matrix { self.scale = scale; self }
}
impl RenderOnce for Matrix {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Matrix { id, dark, shape, scale } = self;
        let (side, dot) = (SIDE * scale, DOT * scale);
        let kept = window.use_keyed_state(id, cx, |_, _| Dots::new(shape));
        let still = cx.reduce_motion();
        kept.update(cx, |d, _| d.to(shape, Instant::now(), dark, still));
        canvas(|_, _, _| {}, move |b, _, window, cx| crate::pane::spark::paint(b, window, cx, move |b, window, cx| {
            let (now, t) = (Instant::now(), (!cx.reduce_motion()).then(|| turn(CROSS)));
            let d = kept.read(cx);
            let moving = d.moving(now);
            for row in 0..5 { for col in 0..5 {
                let Dot { there, hues } = d.dot(now, row, col, dark);
                if there < 0.01 { continue; }
                let full = wave(t, row + col);
                // A dot grows as it comes, instead of only getting lighter.
                let size_of = dot * mix(0.4, 1.0, there);
                let middle = b.origin + point(px((col as f32 + 0.5) * side), px((row as f32 + 0.5) * side));
                let spot = Bounds::centered_at(middle, size(px(size_of), px(size_of)));
                window.paint_quad(fill(spot, tint(hues[1], hues[0], full).opacity(there * mix(PALE, 1.0, full))).corner_radii(px(size_of / 2.0)));
            } }
            if moving { window.request_animation_frame(); } else { pace(30, window, cx); }
        })).size(px(side * 5.0)).flex_none()
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: GPUI brings a `test` of its own.
    use super::{Dots, Shape, wave, TRAIL, TURN};
    use bruh_core::model::{Kind, Step};
    use std::{collections::HashSet, time::{Duration, Instant}};

    const ALL: [Shape; 8] = [Shape::Thinking, Shape::Reading, Shape::Searching, Shape::Making, Shape::Running, Shape::Helping, Shape::Waiting, Shape::Packing];
    fn step(kind: Kind, tool: &str, title: &str) -> Step { Step { kind, tool: tool.into(), title: title.into(), running: true, ..Step::default() } }

    #[test]
    fn each_form_is_another_and_the_same_from_both_sides() {
        assert_eq!(ALL.iter().map(|s| s.rows()).collect::<HashSet<_>>().len(), ALL.len());
        for s in ALL { for row in 0..5 { for col in 0..5 { assert_eq!(s.has(row, col), s.has(row, 4 - col), "{s:?}"); } } }
        // None looks smaller than the others: they all reach the four sides.
        for s in ALL { let r = s.rows(); assert!(r[0] != 0 && r[4] != 0 && r.iter().any(|r| r & 0b10001 == 0b10001), "{s:?}"); }
    }

    #[test]
    fn each_form_has_its_colour_over_dark_and_light() {
        for dark in [true, false] {
            let all: HashSet<String> = ALL.iter().map(|s| format!("{:?}", s.hues(dark)[0])).collect();
            assert_eq!(all.len(), ALL.len());
        }
    }

    #[test]
    fn the_gradient_loops_and_rests_from_full_to_pale() {
        for d in 0..9 { assert!((wave(Some(0.0), d) - wave(Some(1.0), d)).abs() < 1e-4); }
        assert!(wave(Some(0.2), 8) > 0.99);
        assert_eq!(wave(None, 0), 1.0);
        assert!((0..7).all(|d| wave(None, d) > wave(None, d + 1)));
    }

    #[test]
    fn a_change_can_be_cut_short_without_a_jump() {
        let start = Instant::now();
        let mut d = Dots::new(Shape::Thinking);
        d.to(Shape::Reading, start, true, false);
        assert!(d.moving(start) && d.dot(start, 1, 1, true).there > 0.99);
        let half = start + Duration::from_secs_f32(TURN * 0.7);
        let see = |d: &Dots| (0..25).map(|n| d.dot(half, n / 5, n % 5, true)).collect::<Vec<_>>();
        let seen = see(&d);
        d.to(Shape::Waiting, half, true, false);
        for (was, is) in seen.iter().zip(see(&d)) {
            assert!((was.there - is.there).abs() < 1e-4 && (was.hues[0].h - is.hues[0].h).abs() < 1e-3 && (was.hues[0].l - is.hues[0].l).abs() < 1e-3);
        }
        let end = half + Duration::from_secs_f32(TURN + TRAIL + 0.01);
        assert!(!d.moving(end));
        for row in 0..5 { for col in 0..5 { assert_eq!(d.dot(end, row, col, true).there > 0.5, Shape::Waiting.has(row, col)); } }
        d.to(Shape::Packing, end, true, true);
        assert!(!d.moving(end) && d.dot(end, 2, 0, true).there == 0.0);
    }

    #[test]
    fn what_is_done_chooses_the_form() {
        for (one, shape) in [
            (step(Kind::Thinking, "", "Pensando"), Shape::Thinking),
            (step(Kind::Tool, "read_file", "Leyó app.rs"), Shape::Reading),
            (step(Kind::Tool, "grep_search", "Buscó en el proyecto"), Shape::Searching),
            (step(Kind::Tool, "websearch", "Buscó en internet"), Shape::Searching),
            (step(Kind::Edit, "edit_file", "Editó rows.rs"), Shape::Making),
            (step(Kind::Tool, "generate_image", "Creó una imagen"), Shape::Making),
            (step(Kind::Command, "run_command", "Ejecutó un comando"), Shape::Running),
            (step(Kind::Tool, "use_connector", "Usó un conector"), Shape::Helping),
        ] { assert_eq!(Shape::from_step(&one), shape, "{}", one.title); }
        for (draft, doing, compacting, asking, shape) in [
            ("Hola", "", false, false, Shape::Making), ("", "", true, false, Shape::Packing), ("", "", false, true, Shape::Waiting),
            ("", "Ejecutar pruebas del workspace", false, false, Shape::Running), ("", "", false, false, Shape::Thinking), ("", "Contestando", false, false, Shape::Making),
        ] { assert_eq!(Shape::from_activity(&[], draft, doing, compacting, asking), shape, "{doing}"); }
    }
}
