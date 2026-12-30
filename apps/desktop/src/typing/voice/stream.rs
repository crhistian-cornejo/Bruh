//! Word-by-word streaming transcript for voice dictation and live calls, with directional motion blur as each word arrives
//! and settles crisp into place (reusing `speech::reveal::{Buffer, Front, Wake}`).
use crate::speech::reveal::{Buffer, Front, Wake};
use gpui::*;
use std::time::{Duration, Instant};

/// Directional horizontal motion-blur + soft focus kernel for arriving glyphs (weights sum to 1.0).
const MOTION_BLUR: [(f32, f32, f32); 11] = [
    (0.0, 0.0, 0.24),
    (-0.55, 0.0, 0.14),
    (0.55, 0.0, 0.13),
    (-1.15, 0.04, 0.10),
    (1.15, -0.04, 0.08),
    (-1.75, 0.08, 0.06),
    (1.75, -0.08, 0.05),
    (0.0, -0.60, 0.06),
    (0.0, 0.60, 0.06),
    (-0.75, 0.50, 0.04),
    (0.75, -0.50, 0.04),
];

/// Streaming reveal state for live voice transcripts.
pub struct Stream {
    buffer: Buffer,
    front: Front,
    target: String,
    next: Instant,
    active: bool,
}

impl Default for Stream {
    fn default() -> Self {
        Self { buffer: Buffer::default(), front: Front::default(), target: String::new(), next: Instant::now(), active: false }
    }
}

impl Stream {
    /// Resets the streaming state when dictation starts fresh or finishes.
    pub fn reset(&mut self) {
        self.buffer = Buffer::default();
        self.front = Front::default();
        self.target.clear();
        self.next = Instant::now();
        self.active = false;
    }

    /// Feeds the latest transcript snapshot, advances buffered words on schedule, and returns the visible text and active wake.
    pub fn update(&mut self, text: &str, still: bool, now: Instant) -> (String, Option<Wake>) {
        if still {
            self.target = text.to_owned();
            self.buffer = Buffer::new(text);
            self.front = Front::default();
            self.active = !text.is_empty();
            return (text.to_owned(), None);
        }
        if !self.active || text.is_empty() {
            if text.is_empty() {
                self.reset();
                return (String::new(), None);
            }
            self.active = true;
            self.next = now;
        }
        if text != self.target {
            if self.buffer.drained() { self.next = now; }
            self.target = text.to_owned();
            self.buffer.receive(text);
            // A recogniser may replace a whole phrase with a shorter identifier. Keep the
            // settled prefix and let the new suffix arrive even if the total length shrank.
            self.front.wake(0, self.buffer.visible.chars().count(), true, now);
        }
        // Catch up after a missed frame without making the user wait for the whole backlog.
        for _ in 0..16 {
            if self.buffer.drained() || now < self.next { break; }
            self.buffer.advance();
            let step_ms = ((self.buffer.delay().as_millis() as f32) * 0.68).clamp(14.0, 56.0) as u64;
            self.next += Duration::from_millis(step_ms);
        }
        let visible = self.buffer.visible.clone();
        let count = visible.chars().count();
        let wake = self.front.wake(0, count, true, now);
        (visible, wake)
    }

    /// True while buffered words remain or arriving glyphs are still settling.
    pub fn busy(&self, now: Instant) -> bool {
        self.active && (!self.buffer.drained() || self.front.moving(now))
    }
}

/// Wrapped text element that paints settled characters normally and arriving characters with directional motion blur.
/// Clamps display to the latest `max_lines` rows so newly spoken words stay in view on long dictations.
pub(crate) struct StreamWords {
    text: SharedString,
    wake: Wake,
    offset: usize,
    max_lines: usize,
    hidden: usize,
    styled: Option<StyledText>,
    scroll_y: Pixels,
}

impl StreamWords {
    pub(crate) fn new(text: impl Into<SharedString>, wake: Option<Wake>, max_lines: usize) -> Self {
        Self { text: text.into(), wake: wake.unwrap_or_default(), offset: 0, max_lines: max_lines.max(1), hidden: usize::MAX, styled: None, scroll_y: px(0.0) }
    }

    /// A run of the same utterance, starting at this character in the shared reveal timeline.
    pub(super) fn at(mut self, offset: usize) -> Self { self.offset = offset; self }
}

impl Element for StreamWords {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> { None }
    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> { None }

    fn request_layout(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, ()) {
        let base = window.text_style();
        if self.wake.start() != usize::MAX {
            self.hidden = self.text.char_indices().nth(self.wake.start().saturating_sub(self.offset)).map_or(usize::MAX, |(i, _)| i);
        }
        let len = self.text.len();
        let cut = self.hidden.min(len);
        let mut runs = Vec::with_capacity(2);
        if cut > 0 {
            runs.push(TextRun { len: cut, font: base.font(), color: base.color, background_color: None, underline: None, strikethrough: None });
        }
        if cut < len {
            // Arriving glyphs keep their exact measured advance while painted by hand with motion blur below.
            runs.push(TextRun { len: len - cut, font: base.font(), color: base.color.opacity(0.0), background_color: None, underline: None, strikethrough: None });
        }
        if runs.is_empty() {
            runs.push(TextRun { len: 0, font: base.font(), color: base.color, background_color: None, underline: None, strikethrough: None });
        }
        let mut styled = StyledText::new(self.text.clone()).with_runs(runs);
        let (layout, ()) = styled.request_layout(id, inspector, window, cx);
        self.styled = Some(styled);
        (layout, ())
    }

    fn prepaint(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, bounds: Bounds<Pixels>, state: &mut (), window: &mut Window, cx: &mut App) {
        let Some(styled) = self.styled.as_mut() else { return };
        styled.prepaint(id, inspector, bounds, state, window, cx);
        let layout = styled.layout();
        let rows = layout.line_layouts().first().map_or(1, |l| l.wrap_boundaries.len() + 1);
        self.scroll_y = if rows > self.max_lines {
            layout.line_height() * (rows - self.max_lines) as f32
        } else {
            px(0.0)
        };
        if self.scroll_y > px(0.0) {
            let shifted = Bounds::new(point(bounds.origin.x, bounds.origin.y - self.scroll_y), bounds.size);
            styled.prepaint(id, inspector, shifted, state, window, cx);
        }
    }

    fn paint(&mut self, id: Option<&GlobalElementId>, inspector: Option<&InspectorElementId>, bounds: Bounds<Pixels>, state: &mut (), _: &mut (), window: &mut Window, cx: &mut App) {
        let Some(mut styled) = self.styled.take() else { return };
        let layout = styled.layout().clone();
        let shifted = Bounds::new(point(bounds.origin.x, bounds.origin.y - self.scroll_y), bounds.size);
        let plain = window.text_style().color;

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            styled.paint(id, inspector, shifted, state, &mut (), window, cx);
            if self.hidden >= self.text.len() { return; }

            let Some(line) = layout.line_layouts().first().cloned() else { return };
            let one = &line.unwrapped_layout;
            let height = layout.line_height();
            let base = (height - one.ascent - one.descent) / 2.0 + one.ascent;
            let first = self.offset + self.text[..self.hidden].chars().count();
            let (mut row, mut left) = (0usize, px(0.0));
            let mut boundaries = line.wrap_boundaries.iter().peekable();

            for (run_ix, run) in one.runs.iter().enumerate() {
                for (glyph_ix, glyph) in run.glyphs.iter().enumerate() {
                    if boundaries.peek().is_some_and(|b| b.run_ix == run_ix && b.glyph_ix == glyph_ix) {
                        boundaries.next();
                        row += 1;
                        left = glyph.position.x;
                    }
                    if glyph.index < self.hidden { continue; }
                    let light = self.wake.light(first + self.text[self.hidden..glyph.index].chars().count());
                    if light <= 0.0 { continue; }
                    let ease = 1.0_f32 - (1.0_f32 - light).powi(3);
                    let settle = 1.0 - ease;
                    let origin = point(
                        shifted.left() + glyph.position.x - left + px(5.2 * settle),
                        shifted.top() + height * row as f32 + base + px(2.0 * settle),
                    );
                    if glyph.is_emoji {
                        if ease > 0.45 { let _ = window.paint_emoji(origin, run.font_id, glyph.id, one.font_size); }
                        continue;
                    }
                    let alpha = (ease * 1.12).min(1.0);
                    let blur = 3.1 * settle;
                    if blur < 0.22 {
                        let _ = window.paint_glyph(origin, run.font_id, glyph.id, one.font_size, plain.opacity(alpha));
                    } else {
                        for (ox, oy, weight) in MOTION_BLUR {
                            let at = origin + point(px(ox * blur), px(oy * blur));
                            let _ = window.paint_glyph(at, run.font_id, glyph.id, one.font_size, plain.opacity(alpha * weight));
                        }
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::Stream;
    use std::time::{Duration, Instant};

    #[test]
    fn words_stream_progressively_and_settle() {
        let mut s = Stream::default();
        let t0 = Instant::now();
        let (v0, w0) = s.update("Hola mundo desde Bruh", false, t0);
        assert_eq!(v0, "Hola");
        assert!(w0.is_some() && s.busy(t0));

        let mut now = t0;
        let mut last = v0;
        for _ in 0..40 {
            now += Duration::from_millis(25);
            let (v, _) = s.update("Hola mundo desde Bruh", false, now);
            last = v;
        }
        assert_eq!(last, "Hola mundo desde Bruh");
        assert!(!s.busy(now + Duration::from_secs(1)));
    }

    #[test]
    fn a_shorter_correction_arrives_and_a_slow_frame_catches_up() {
        let t = Instant::now();
        let mut s = Stream::default();
        s.update("En vois punto erre ese y sigue", false, t);
        let (text, _) = s.update("En vois punto erre ese y sigue", false, t + Duration::from_millis(420));
        assert_eq!(text, "En vois punto erre ese y sigue");
        let (text, wake) = s.update("En voice.rs", false, t + Duration::from_secs(2));
        assert_eq!(text, "En voice.rs");
        assert_eq!(wake.unwrap().start(), "En voi".chars().count());
    }

    #[test]
    fn reduce_motion_shows_full_text_without_blur_wake() {
        let mut s = Stream::default();
        let (v, w) = s.update("Texto completo al instante", true, Instant::now());
        assert_eq!(v, "Texto completo al instante");
        assert!(w.is_none());
    }
}
