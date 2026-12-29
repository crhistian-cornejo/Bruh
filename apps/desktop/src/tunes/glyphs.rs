//! The symbols of the player, from the icons of the app in one ink; and the logos of the three services, in theirs.
use crate::{look::icon, symbols::Weight};
use gpui::{prelude::*, *};
use std::sync::{Arc, LazyLock};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mark {
    Play, Pause, Back, Forward, Heart, HeartFull, Speaker, SpeakerLoud,
    Shuffle, Repeat, Photo, Brush, Bubble, Down,
    /// The three services.
    AppleMusic, Spotify, YouTube,
    /// One of the icons of the app.
    Icon(&'static str),
}

static LOGOS: LazyLock<[Arc<Image>; 3]> = LazyLock::new(|| [
    Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../../assets/services/Apple Music.png").to_vec())),
    Arc::new(Image::from_bytes(ImageFormat::Png, include_bytes!("../../assets/services/Spotify.png").to_vec())),
    Arc::new(Image::from_bytes(ImageFormat::Svg, include_bytes!("../../assets/services/YouTube.svg").to_vec())),
]);
fn logo(what: Mark) -> Option<Arc<Image>> {
    let i = match what { Mark::AppleMusic => 0, Mark::Spotify => 1, Mark::YouTube => 2, _ => return None };
    Some(LOGOS[i].clone())
}

/// A symbol in a square of that side.
pub fn mark(what: Mark, size: f32, ink: Hsla) -> AnyElement {
    if let Some(logo) = logo(what) {
        // As ConnectorIcon: the logo of the brand in its colours on a white tile.
        return div().size(px(size)).flex_none().p(px(size * 0.095)).rounded(px(size * 0.24)).bg(white()).child(img(logo).size_full().object_fit(ObjectFit::Contain)).into_any_element();
    }
    let (name, weight) = match what {
        Mark::Play => ("play", None), Mark::Pause => ("pause", None), Mark::Back => ("skip-back", None), Mark::Forward => ("skip-forward", None),
        // Full or empty is what it says, whatever the style of the icons.
        Mark::Heart => ("heart", Some(Weight::Regular)), Mark::HeartFull => ("heart", Some(Weight::Fill)),
        Mark::Speaker => ("volume", None), Mark::SpeakerLoud => ("volume-2", None),
        Mark::Shuffle => ("shuffle", None), Mark::Repeat => ("repeat", None), Mark::Photo => ("image", None), Mark::Brush => ("palette", None), Mark::Bubble => ("message-circle", None), Mark::Down => ("chevron-down", None),
        Mark::Icon(name) => (name, None),
        Mark::AppleMusic | Mark::Spotify | Mark::YouTube => unreachable!("the logos are pictures"),
    };
    icon(name).when_some(weight, |i, w| i.weight(w)).size(px(size)).text_color(ink).into_any_element()
}

/// The mark of a service.
pub fn service(app: &str) -> Mark { match app { "Music" => Mark::AppleMusic, "Spotify" => Mark::Spotify, "YouTube Music" => Mark::YouTube, _ => Mark::Icon("music") } }
pub fn service_title(app: &str) -> String { if app == "Music" { "Apple Music".into() } else { app.into() } }
