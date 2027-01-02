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

/// The cat of Bruh in the empty pages of the new interface, in the ink of the text: its parts have their own strength in the drawing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Scene { Sleep, Box, Branch, Papers, Search }
impl Scene {
    fn data(self) -> &'static [u8] {
        match self {
            Self::Sleep => include_bytes!("../../assets/illustrations/cat-sleep.svg"),
            Self::Box => include_bytes!("../../assets/illustrations/cat-box.svg"),
            Self::Branch => include_bytes!("../../assets/illustrations/cat-branch.svg"),
            Self::Papers => include_bytes!("../../assets/illustrations/cat-papers.svg"),
            Self::Search => include_bytes!("../../assets/illustrations/cat-search.svg"),
        }
    }
    /// The one that goes with what an empty page is of.
    pub(crate) fn of(icon: &str) -> Scene {
        match icon {
            "search" => Self::Search,
            "git-pull-request" | "git-branch" | "file-diff" | "diff" => Self::Branch,
            "folder" | "files" | "file-text" | "doc.richtext" | "table" | "book" => Self::Papers,
            "inbox" | "archive" | "key" => Self::Box,
            _ => Self::Sleep,
        }
    }
    pub(crate) fn draw(self, wide: f32, ink: Hsla) -> AnyElement { svg().data(self.data()).w(px(wide)).h(px(wide * 150.0 / 220.0)).flex_none().text_color(ink).into_any_element() }
}
impl From<Illustration> for Scene {
    fn from(one: Illustration) -> Scene { match one { Illustration::Inbox | Illustration::Archive => Scene::Box, Illustration::Changes => Scene::Branch, Illustration::Tasks | Illustration::Later | Illustration::Agents => Scene::Sleep } }
}

#[cfg(test)]
mod tests {
    use super::{Illustration::*, Scene};
    use resvg::{tiny_skia, usvg};

    #[test]
    fn the_cat_is_whole_in_every_page() {
        for scene in [Scene::Sleep, Scene::Box, Scene::Branch, Scene::Papers, Scene::Search] {
            let tree = usvg::Tree::from_data(scene.data(), &usvg::Options::default()).unwrap();
            let mut pixels = tiny_skia::Pixmap::new(220, 150).unwrap();
            resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixels.as_mut());
            assert!(pixels.pixels().iter().filter(|p| p.alpha() > 40).count() > 1500, "{scene:?} is blank");
            assert!(pixels.pixels().iter().enumerate().all(|(i, p)| p.alpha() == 0 || (2..218).contains(&(i % 220)) && (2..148).contains(&(i / 220))), "{scene:?} touches an edge");
        }
    }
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
