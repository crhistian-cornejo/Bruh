//! Who someone is.
use crate::theme::Look;
use gpui::{prelude::*, *};

enum Face { Letter, Picture(ImageSource), Coming }
/// The picture of a person, round. Without one, the first letter of their name on a colour that is always theirs.
#[derive(IntoElement)]
pub struct Avatar { name: SharedString, size: f32, face: Face }
impl Avatar {
    pub fn new(name: impl Into<SharedString>, size: f32) -> Avatar { Avatar { name: name.into(), size, face: Face::Letter } }
    pub fn picture(mut self, picture: Option<impl Into<ImageSource>>) -> Avatar { if let Some(p) = picture { self.face = Face::Picture(p.into()); } self }
    /// Its picture is on its way: its place stays grey, so that the letter does not come and go.
    pub fn coming(mut self) -> Avatar { self.face = Face::Coming; self }
}
/// Where in the wheel of colours a name falls, from 0 to 1.
fn hue(name: &str) -> f32 { (name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)) % 360) as f32 / 360.0 }
fn first(name: &str) -> String { name.chars().next().unwrap_or('?').to_uppercase().to_string() }
impl RenderOnce for Avatar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let (l, Avatar { name, size, face }) = (Look::of(cx), self);
        let round = div().size(px(size)).flex_none().rounded_full();
        match face {
            Face::Picture(picture) => round.overflow_hidden().bg(l.ink.opacity(0.1)).child(img(picture).size_full().rounded_full().object_fit(ObjectFit::Cover)),
            Face::Coming => round.bg(l.ink.opacity(0.1)),
            Face::Letter => {
                let hue = hue(&name);
                let (ground, ink) = if l.paper.l < 0.5 { (hsla(hue, 0.38, 0.30, 1.0), hsla(hue, 0.75, 0.86, 1.0)) } else { (hsla(hue, 0.60, 0.87, 1.0), hsla(hue, 0.70, 0.25, 1.0)) };
                round.flex().items_center().justify_center().bg(ground).text_color(ink).text_size(px(size * 0.52)).line_height(px(size)).font_weight(FontWeight::SEMIBOLD).child(first(&name))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{first, hue};
    #[test]
    fn a_name_always_has_its_colour_and_its_letter() {
        assert_eq!(hue("lucia"), hue("lucia"));
        assert!(hue("lucia") != hue("pablo") && (0.0..1.0).contains(&hue("")));
        assert_eq!([first("ñandú"), first("")], ["Ñ", "?"]);
    }
}
