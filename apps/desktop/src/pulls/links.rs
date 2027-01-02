//! Where the link of a pull request goes when it is pressed, wherever it is written: to its page here, or to GitHub if that is what
//! the user chose.
use super::*;
use bruh_core::pulls::refs;

/// Whether they open in Bruh. On unless the user turns it off.
pub const PREF: &str = "pullsHere";

/// A link of the web that was pressed. Anything that is not a pull request goes to the browser.
pub fn follow(url: &str, window: &mut Window, cx: &mut App) {
    let (Some(at), Some(room)) = (refs::of_url(url), crate::outputs::room(cx)) else { return cx.open_url(url) };
    let url = url.to_owned();
    // The one that hears the press may be the room itself: what is chosen is read once it is free.
    window.defer(cx, move |window, cx| {
        let here = room.update(cx, |room, cx| { let here = room.body.prefs.on(PREF, true); if here { open(room, at, lines(&url), window, cx); } here });
        if !here.unwrap_or(false) { cx.open_url(&url); }
    });
}
/// Its page, whatever the user chose: asked for by name.
pub fn show(room: &mut Room, url: &str, window: &mut Window, cx: &mut Context<Room>) {
    if let Some(at) = refs::of_url(url) { open(room, at, lines(url), window, cx); }
}
/// The address points to its changed files, not to what was said of it.
fn lines(url: &str) -> bool { url.split(['?', '#']).next().is_some_and(|u| u.trim_end_matches('/').ends_with("/files")) }

/// The page of that one.
pub fn visit(room: &mut Room, repo: Repo, number: u64, window: &mut Window, cx: &mut Context<Room>) { open(room, (repo, number), false, window, cx); }
fn open(room: &mut Room, at: At, lines: bool, window: &mut Window, cx: &mut Context<Room>) {
    // A paper that was being read would stay over the page.
    crate::cards::put_away(cx);
    choose(room, Some(at), cx);
    stage::open(room, Page::Pulls, window, cx);
    if lines { turn(room, Tab::Changes, cx); }
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_address_of_its_files_opens_on_its_changes() {
        for url in ["https://github.com/acme/tienda/pull/2/files", "https://github.com/acme/tienda/pull/2/files/", "https://github.com/acme/tienda/pull/2/files#diff-1"] { assert!(super::lines(url), "{url}"); }
        for url in ["https://github.com/acme/tienda/pull/2", "https://github.com/acme/tienda/pull/2#files", "https://github.com/acme/tienda/pull/2/checks?x=/files"] { assert!(!super::lines(url), "{url}"); }
    }
}
