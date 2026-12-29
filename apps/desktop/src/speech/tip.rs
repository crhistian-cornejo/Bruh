//! The labels of `bruh_ui`, and the one of a link or a file inside an answer, which says what it opens.
pub use bruh_ui::tips::*;
use gpui::*;

/// For a link or a file inside a sentence, from the paint of its words.
pub(super) fn over_hit(hit: &Hitbox, url: &str, window: &mut Window, cx: &mut App) {
    let words = match super::blocks::file(url) {
        // It opens beside the chat; only what cannot be shown there is shown where it is.
        Some(path) if crate::cards::reads(path) => tf!("Abrir {}", path.split('#').next().unwrap_or(path).rsplit(['/', '\\']).next().unwrap_or(path)),
        Some(path) => { let name = path.rsplit(['/', '\\']).next().unwrap_or(path); if cfg!(target_os = "windows") { tf!("Mostrar {} en el Explorador", name) } else { tf!("Mostrar {} en Finder", name) } }
        None => url.split("://").nth(1).map(|r| tf!("Abrir {}", r.split(['/', '?', '#']).next().unwrap_or(r))).unwrap_or_default(),
    };
    over_words(hit, &format!("link {url}"), words, window, cx);
}
