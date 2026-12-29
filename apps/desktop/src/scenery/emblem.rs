//! The emblem of Bruh, small beside a name.
use gpui::*;
use std::sync::{Arc, LazyLock};

static PICTURE: LazyLock<Arc<Image>> = LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../../assets/Emblem.png").to_vec())));

/// 28 points is its size in the Swift app.
pub fn emblem(size: f32) -> impl IntoElement { img(PICTURE.clone()).size(px(size)).flex_none() }

#[cfg(test)]
mod tests {
    #[test]
    fn the_picture_is_there() { assert!(super::PICTURE.bytes().starts_with(b"\x89PNG")); }
}
