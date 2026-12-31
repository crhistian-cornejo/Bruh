//! The Image gallery and the two exposures of each built-in wallpaper.
use gpui::{App, Asset, ImageCacheError, ImageSource, RenderImage, Window};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Photo { Own, Margaritas, Cala, Brisa, Siesta, Pileta, Verano }

impl Photo {
    pub const GALLERY: [Self; 6] = [Self::Margaritas, Self::Cala, Self::Brisa, Self::Siesta, Self::Pileta, Self::Verano];

    pub fn key(self) -> &'static str {
        match self {
            Self::Own => "image", Self::Margaritas => "image-margaritas", Self::Cala => "image-cala", Self::Brisa => "image-brisa",
            Self::Siesta => "image-siesta", Self::Pileta => "image-pileta", Self::Verano => "image-verano",
        }
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Own => t!("Imagen"), Self::Margaritas => "Margaritas", Self::Cala => "Cala", Self::Brisa => "Brisa",
            Self::Siesta => "Siesta", Self::Pileta => "Pileta", Self::Verano => "Verano",
        }
    }
    pub fn read(self, dark: bool) -> image::ImageResult<image::DynamicImage> {
        let bytes: &[u8] = match (self, dark) {
            (Self::Own, _) => return super::backdrop::picture(&super::picture_file()),
            (Self::Margaritas, false) => include_bytes!("../../assets/backgrounds/margaritas-light.webp"),
            (Self::Margaritas, true) => include_bytes!("../../assets/backgrounds/margaritas-dark.webp"),
            (Self::Cala, false) => include_bytes!("../../assets/backgrounds/cala-light.webp"),
            (Self::Cala, true) => include_bytes!("../../assets/backgrounds/cala-dark.webp"),
            (Self::Brisa, false) => include_bytes!("../../assets/backgrounds/brisa-light.webp"),
            (Self::Brisa, true) => include_bytes!("../../assets/backgrounds/brisa-dark.webp"),
            (Self::Siesta, false) => include_bytes!("../../assets/backgrounds/siesta-light.webp"),
            (Self::Siesta, true) => include_bytes!("../../assets/backgrounds/siesta-dark.webp"),
            (Self::Pileta, false) => include_bytes!("../../assets/backgrounds/pileta-light.webp"),
            (Self::Pileta, true) => include_bytes!("../../assets/backgrounds/pileta-dark.webp"),
            (Self::Verano, false) => include_bytes!("../../assets/backgrounds/verano-light.webp"),
            (Self::Verano, true) => include_bytes!("../../assets/backgrounds/verano-dark.webp"),
        };
        image::load_from_memory_with_format(bytes, image::ImageFormat::WebP)
    }
    pub fn preview(self, dark: bool, wide: f32, high: f32) -> ImageSource {
        if self == Self::Own { return crate::shown::at(super::picture_file(), wide, high); }
        ImageSource::from(move |window: &mut Window, cx: &mut App| window.use_asset::<Sample>(&(self, dark), cx))
    }
}

/// The samples that were read: GPUI keeps each for ever, at four megabytes, and once more in the graphics card.
static READ: std::sync::Mutex<Vec<(Photo, bool)>> = std::sync::Mutex::new(vec![]);
/// Nobody looks at the gallery: its samples go, and are read again if someone comes back.
pub fn let_go(cx: &mut App) {
    for source in std::mem::take(&mut *READ.lock().unwrap()) {
        if let Some(Ok(image)) = cx.fetch_asset::<Sample>(&source) { cx.drop_image(image, None); }
        cx.remove_asset::<Sample>(&source);
    }
}

// Share one downsampled image between the card, General and the pinned preview.
struct Sample;
impl Asset for Sample {
    type Source = (Photo, bool);
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load((photo, dark): Self::Source, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        READ.lock().unwrap().push((photo, dark));
        async move {
            let full = photo.read(dark).map_err(|e| ImageCacheError::Image(Arc::new(e)))?;
            let mut pixels = full.thumbnail(1280, 800).to_rgba8();
            for p in pixels.pixels_mut() { p.0.swap(0, 2); }
            Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
        }
    }
}
