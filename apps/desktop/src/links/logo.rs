//! The logo of an app (`ConnectorIcon.swift`): the one Bruh brings, on white, the one of the app installed here, or a symbol
//! in the ink of the text.
use crate::look::{Look, glyph};
use bruh_core::connectors::key;
use gpui::{prelude::*, *};
use std::{collections::HashMap, sync::{Arc, LazyLock, Mutex}};

macro_rules! bring { ($($file:literal),* $(,)?) => { &[$(($file, include_bytes!(concat!("../../assets/services/", $file)) as &[u8])),*] } }
/// Named after their app.
const FILES: &[(&str, &[u8])] = bring!(
    "Adobe.png",
    "Airtable.png",
    "Amplitude.png",
    "Anthropic.svg",
    "Apple Music.png",
    "Asana.png",
    "Atlassian.png",
    "Box.png",
    "Buffer.png",
    "Canva.png",
    "ChatGPT Space.png",
    "ClickUp.png",
    "Cloudflare.png",
    "Datadog.png",
    "DeepL.png",
    "Dropbox.png",
    "ElevenLabs.svg",
    "Excalidraw.png",
    "Figma.png",
    "GitHub.png",
    "Gmail.png",
    "Google Calendar.png",
    "Google Contacts.png",
    "Google Docs.png",
    "Google Drive.png",
    "Google Flow.png",
    "Google Sheets.png",
    "Google Slides.png",
    "Google.png",
    "Granola.png",
    "Hex.png",
    "HubSpot.png",
    "Hugging Face.svg",
    "Linear.png",
    "Metricool.png",
    "Microsoft Outlook Calendar.png",
    "Microsoft Teams.png",
    "Miro.png",
    "Netlify.svg",
    "Notion.png",
    "OpenAI Platform.png",
    "OpenAI.svg",
    "Perplexity.png",
    "Pets.svg",
    "Phonic.svg",
    "Plugin Management.svg",
    "Raylight.png",
    "Recraft.png",
    "Resend.png",
    "SciSpace.png",
    "Sites.svg",
    "Slack.png",
    "Splice.png",
    "Spotify.png",
    "Stripe.png",
    "Supabase.png",
    "Todoist.png",
    "Trello.png",
    "Vercel.png",
    "Video Understanding.png",
    "Writing Style.svg",
    "YouTube.svg",
    "Zoom.png",
    "antigravity.svg",
    "claude.svg",
    "codex.svg",
    "cursor.svg",
    "devin.svg",
    "grok.svg",
    "monday.com.png",
    "opencode.svg",
    "vidIQ.png"
);
/// The ones only this app brings (see NOTICE).
const OWN: &[(&str, &[u8])] = &[("WhatsApp.svg", include_bytes!("../../assets/brands/WhatsApp.svg")), ("Messages.svg", include_bytes!("../../assets/brands/Messages.svg"))];
/// These fill their square: no air around them.
const FILLED: [&str; 21] = ["google flow", "perplexity", "raylight", "recraft", "resend", "plugin management", "video understanding", "amplitude", "box", "buffer", "datadog", "dropbox", "granola", "hex", "hubspot", "linear", "metricool", "miro", "stripe", "todoist", "zoom"];

/// Whether the logo of this app comes with Bruh; the phone has the same files.
pub fn brought(key: &str) -> bool { FILES.iter().any(|(file, _)| file.rsplit_once('.').is_some_and(|(name, _)| name.to_lowercase() == key)) }

/// Read once, the first time each is shown.
fn picture(key: &str) -> Option<Arc<Image>> {
    static SHOWN: LazyLock<Mutex<HashMap<&'static str, Arc<Image>>>> = LazyLock::new(Default::default);
    let (file, bytes) = FILES.iter().chain(OWN).find(|(file, _)| file.rsplit_once('.').is_some_and(|(name, _)| name.to_lowercase() == key))?;
    let format = if file.ends_with(".svg") { ImageFormat::Svg } else { ImageFormat::Png };
    Some(SHOWN.lock().unwrap().entry(file).or_insert_with(|| Arc::new(Image::from_bytes(format, bytes.to_vec()))).clone())
}

/// The logo of an app for a row of a menu.
pub fn mark(name: &str) -> impl Fn(f32, &mut Window, &mut App) -> AnyElement + 'static {
    let name = name.to_owned();
    move |size, _, cx| logo(&name, size, &Look::of(cx)).into_any_element()
}

pub fn logo(name: &str, size: f32, l: &Look) -> Div {
    let key = key(name);
    let around = div().flex_none().size(px(size));
    if let Some(image) = picture(&key) {
        let pad = if FILLED.contains(&key.as_str()) { 0.0 } else { size * 0.095 };
        return around.rounded(px(size * 0.24)).bg(gpui::white()).p(px(pad)).child(img(ImageSource::Image(image)).size_full().object_fit(ObjectFit::Contain).when(pad == 0.0, |i| i.rounded(px(size * 0.24))));
    }
    around.child(Other { name: name.to_owned(), key, size, ink: l.ink })
}

/// The same with no tile under it, for a row where the tile would be one shape too many.
pub fn bare(name: &str, size: f32, l: &Look) -> Div {
    match picture(&key(name)) {
        Some(image) => div().flex_none().size(px(size)).child(img(ImageSource::Image(image)).size_full().object_fit(ObjectFit::Contain)),
        None => logo(name, size, l),
    }
}

/// Black on nothing: by night these need their white tile.
const BLACK: [&str; 2] = ["splice", "pets"];
/// With no tile when it can do without: the ones that fill their square keep its round corners.
pub fn loose(name: &str, size: f32, l: &Look) -> Div {
    let key = key(name);
    if FILLED.contains(&key.as_str()) || l.paper.l < 0.5 && BLACK.contains(&key.as_str()) { logo(name, size, l) } else { bare(name, size, l) }
}

/// One Bruh does not bring: the icon of the app installed here, which is read with the window at hand, or a symbol.
#[derive(IntoElement)]
struct Other { name: String, key: String, size: f32, ink: Hsla }
impl RenderOnce for Other {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = self.size;
        if let Some(image) = super::apps::installed(&self.key, cx) {
            // The icons of apps carry air around them (`scaleEffect(1.12)`).
            let side = size * 1.12;
            return div().size(px(size)).relative().child(img(ImageSource::Image(image)).absolute().left(px((size - side) / 2.0)).top(px((size - side) / 2.0)).size(px(side)));
        }
        let symbol = match self.name.as_str() { "Automations" => "calendar-clock", "Búsqueda web" => "globe", "Generación de imágenes" => "image", "Codex Document Control" => "file", "Hotline" => "phone", "Safety Settings" => "shield",
            "Terminal" => "terminal", "Archivos" | "Finder" => "folder", "Pantalla" => "monitor", "Mapas" => "map-pin", "Imágenes" => "image", "Lienzo" => "square.on.circle", "Skill" => "toolbox", _ => "wrench" };
        div().size(px(size)).flex().items_center().justify_center().rounded(px(size * 0.22)).bg(self.ink.opacity(0.08)).child(glyph(symbol, size * 0.65, self.ink))
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`: gpui brings a `test` of its own.
    use super::{key, picture};
    #[test]
    fn the_known_apps_have_their_logo() {
        for name in ["Gmail", "Google Drive", "Google", "Phonic", "monday.com", "ElevenLabs MCP", "Hugging Face", "vidIQ", "Claude Docs", "Teams", "Zoom", "WhatsApp", "Slack", "Messages"] { assert!(picture(&key(name)).is_some(), "{name}"); }
        assert!(picture(&key("Una app cualquiera")).is_none());
    }
}
