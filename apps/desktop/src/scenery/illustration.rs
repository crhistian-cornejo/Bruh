//! Single-ink drawings for empty views. GPUI tints the SVG mask with the current text colour.
use gpui::{prelude::*, *};

#[derive(Clone, Copy, Debug)]
pub(crate) enum Illustration { Tasks, Inbox, Later, Archive, Changes, Agents }

impl Illustration {
    fn data(self) -> &'static [u8] {
        match self {
            Self::Tasks => include_bytes!("../../assets/illustrations/tasks-empty.svg"),
            Self::Inbox => include_bytes!("../../assets/illustrations/inbox-empty.svg"),
            Self::Later => include_bytes!("../../assets/illustrations/later-empty.svg"),
            Self::Archive => include_bytes!("../../assets/illustrations/archive-empty.svg"),
            Self::Changes => include_bytes!("../../assets/illustrations/changes-empty.svg"),
            Self::Agents => include_bytes!("../../assets/illustrations/agents-empty.svg"),
        }
    }

    pub(crate) fn draw(self, side: f32, ink: Hsla) -> impl IntoElement {
        svg().data(self.data()).size(px(side)).flex_none().text_color(ink)
    }
}

#[cfg(test)]
mod tests {
    use super::Illustration::*;
    use resvg::{tiny_skia, usvg};

    #[test]
    fn illustrations_render_with_clear_margins_at_panel_size() {
        for art in [Tasks, Inbox, Later, Archive, Changes, Agents] {
            let tree = usvg::Tree::from_data(art.data(), &usvg::Options::default()).unwrap();
            let mut pixels = tiny_skia::Pixmap::new(78, 78).unwrap();
            let scale = 78.0 / tree.size().width();
            resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixels.as_mut());
            assert!(pixels.pixels().iter().any(|p| p.alpha() > 200), "{art:?} is blank");
            for (i, p) in pixels.pixels().iter().enumerate() {
                if p.alpha() > 0 {
                    assert!((1..77).contains(&(i % 78)) && (1..77).contains(&(i / 78)), "{art:?} touches an edge");
                }
            }
        }
    }
}
