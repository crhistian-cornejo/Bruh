use std::{collections::HashMap, ptr::NonNull};

use block2::RcBlock;
use dispatch2::DispatchQueue;
use objc2::{rc::Retained, runtime::{AnyObject, NSObjectProtocol, ProtocolObject}};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSRunningApplication, NSWorkspace};
use objc2_core_graphics::{CGEvent, CGEventTapLocation};
use objc2_foundation::{NSDistributedNotificationCenter, NSNotification, NSNumber, NSPoint, NSString, NSURL};

use super::script;
use crate::music::*;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" { fn AXIsProcessTrusted() -> u8; }
pub fn trusted() -> bool { unsafe { AXIsProcessTrusted() != 0 } }

pub fn bundle(app: &str) -> &str { match app { "Spotify" => "com.spotify.client", "Music" => "com.apple.Music", "WhatsApp" => "net.whatsapp.WhatsApp", other => other } }
pub fn running(bundle: &str) -> bool { NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle)).count() > 0 }
fn place(bundle: &str) -> Option<Retained<NSURL>> { NSWorkspace::sharedWorkspace().URLForApplicationWithBundleIdentifier(&NSString::from_str(bundle)) }
/// The browsers that are open and can be asked. Firefox has no scripts, so it is left out.
fn browsers() -> Vec<&'static str> { PLAYERS.iter().filter(|p| p.3 && p.0 != "org.mozilla.firefox" && running(p.0)).map(|p| p.0).collect() }

/// -1743 is «not allowed»; anything else is a player that did not answer.
const REFUSED: i64 = -1743;

/// The first tab with YouTube Music and what it answered.
fn ask(page: &str) -> Result<Option<Tab>, Blocked> {
    let mut blocked = false;
    for browser in browsers() {
        match script(&WebPlayer::script(browser, page)) {
            Ok(reply) if !reply.text(2).is_empty() => return Ok(Some(Tab { bundle: browser.into(), title: reply.text(1), url: reply.text(2), answer: reply.text(3), refused: reply.on(4) })),
            Err(REFUSED) => blocked = true,
            _ => {}
        }
    }
    if blocked { Err(Blocked) } else { Ok(None) }
}
/// The title and address of the first tab with music. Asking a browser needs the user's permission once.
fn tab(browser: &str) -> Option<(String, String)> {
    if browser == "org.mozilla.firefox" { return None }
    let name = if browser == "com.apple.Safari" { "name" } else { "title" };
    let test = MUSIC_SITES.map(|site| format!("u contains \"{site}\"")).join(" or ");
    let reply = script(&format!(r#"with timeout of 2 seconds
  tell application id "{browser}"
    repeat with w in windows
      repeat with t in tabs of w
        set u to URL of t
        if {test} then return {{{name} of t, u}}
      end repeat
    end repeat
  end tell
end timeout
return {{"", ""}}"#)).ok()?;
    (!reply.text(1).is_empty()).then(|| (reply.text(1), reply.text(2)))
}

/// The music keys of the keyboard, for a player that only listens to those. macOS sends them to whoever plays.
fn press(command: Control) {
    let Some(key) = command.key().filter(|_| trusted()) else { return };
    DispatchQueue::main().exec_async(move || for state in [0xA, 0xB] {
        let event = NSEvent::otherEventWithType_location_modifierFlags_timestamp_windowNumber_context_subtype_data1_data2(
            NSEventType::SystemDefined, NSPoint::ZERO, NSEventModifierFlags(state << 8), 0.0, 0, None, 8, ((key as isize) << 16) | (state << 8) as isize, -1);
        if let Some(event) = event.and_then(|e| e.CGEvent()) { CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event)) }
    });
}

const LISTS: &str = r#"with timeout of 8 seconds
  tell application "Music"
    set found to {}
    repeat with p in user playlists
      try
        if special kind of p is none then set end of found to {persistent ID of p, name of p, count of tracks of p}
      end try
      if (count of found) > 79 then exit repeat
    end repeat
    return found
  end tell
end timeout"#;

/// Plays the song of the library with that name. The words come from a model or a catalogue, so nothing of them can leave their quotes.
fn own_song(artist: &str, title: &str) -> String {
    let safe = |text: &str| text.chars().filter(|c| !c.is_control()).take(120).collect::<String>().replace('\\', "\\\\").replace('"', "\\\"");
    format!(r#"with timeout of 6 seconds
  tell application "Music"
    set found to (every track of library playlist 1 whose name contains "{}" and artist contains "{}")
    if (count of found) is 0 then return "no"
    play (item 1 of found)
    return "ok"
  end tell
end timeout"#, safe(title), safe(artist))
}

/// A song of Spotify inside its list: the ones after it follow.
fn within(uri: &str, list: &str) -> String { format!("tell application \"Spotify\" to play track \"{uri}\" in context \"{list}\"") }
fn place_in(id: &str, at: usize) -> String { format!("tell application \"Music\" to play track {} of (first user playlist whose persistent ID is \"{id}\")", at.max(1)) }
fn hush(app: &str) -> String {
    format!(r#"with timeout of 3 seconds
  tell application "{app}"
    if player state is playing then
      pause
      return "yes"
    end if
  end tell
end timeout
return "no""#)
}
/// Four columns: a question for each song of a long list would take seconds.
fn tracks_of(id: &str) -> String {
    format!(r#"with timeout of 12 seconds
  tell application "Music"
    set p to first user playlist whose persistent ID is "{id}"
    set n to count of tracks of p
    if n > 300 then set n to 300
    if n is 0 then return {{{{}}, {{}}, {{}}, {{}}}}
    return {{name of tracks 1 thru n of p, artist of tracks 1 thru n of p, album of tracks 1 thru n of p, duration of tracks 1 thru n of p}}
  end tell
end timeout"#)
}
/// Tells a player something and, if it answers by coming to the front, hides it: the user stays where they were.
fn behind(bundle: &str, work: impl FnOnce() -> bool) -> bool {
    let front = || NSWorkspace::sharedWorkspace().frontmostApplication().and_then(|a| a.bundleIdentifier()).map(|b| b.to_string());
    let before = front();
    let done = work();
    if before.as_deref() != Some(bundle) {
        for _ in 0..3 {
            if front().as_deref() == Some(bundle) { for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(bundle)) { app.hide(); } break }
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
    }
    done
}

#[derive(Default)]
pub struct Real;
impl Real { fn matching() -> Option<OtherPlayer> { OtherPlayer::matching(&super::audio::sounding(), running) } }

impl Players for Real {
    fn open(&self, app: &str) -> bool { if app == WebPlayer::NAME { !browsers().is_empty() } else { running(bundle(app)) } }
    fn installed(&self, app: &str) -> bool { place(bundle(app)).is_some() }
    fn launch(&self, app: &str) -> bool {
        if app == WebPlayer::NAME { return self.visit(WebPlayer::HOME) }
        place(bundle(app)).is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url))
    }
    fn read(&self, app: &str, command: Control) -> Result<Option<Song>, Blocked> {
        if app == WebPlayer::NAME {
            let Some(tab) = ask(&format!("{}{}", WebPlayer::order(command), WebPlayer::STATUS))? else { return Ok(None) };
            // Without the page there are only the keys, and whether that browser sounds.
            let sounding = tab.refused && Self::matching().is_some_and(|p| p.bundle == tab.bundle);
            if tab.refused { press(command) }
            return Ok(WebPlayer::song(&tab, sounding));
        }
        let reply = script(&Song::query(app, command)).map_err(|_| Blocked)?;
        if reply.count() < 6 || reply.text(2).is_empty() { return Ok(None) }
        let duration = reply.number(5);
        Ok(Some(Song {
            app: app.into(), title: reply.text(2), artist: reply.text(3), album: reply.text(4), duration: if app == "Spotify" && duration > 10_000.0 { duration / 1000.0 } else { duration },
            playing: reply.on(1), position: reply.number(6), art_url: reply.text(7), media_id: reply.text(8), volume: reply.at(9).map(|v| v.0.int32Value()).filter(|v| *v >= 0),
            shuffle: reply.on(10), repeating: reply.on(11), favorite: (reply.count() >= 12 && reply.text(12) != "none").then(|| reply.on(12)), ..Song::default()
        }))
    }
    fn assets(&self, song: &Song) -> (Option<Vec<u8>>, String) {
        if song.app != "Music" { return Default::default() }
        match script(Song::ASSETS) {
            Ok(reply) if reply.text(1) == song.title && reply.text(2) == song.artist => (reply.at(3).map(|art| art.data()).filter(|art| art.len() > 16), reply.text(4)),
            _ => Default::default(),
        }
    }
    fn sounding(&self) -> Option<OtherPlayer> { Self::matching() }
    fn elsewhere(&self, tabs: bool) -> Option<OtherPlayer> {
        let mut found = Self::matching()?;
        if tabs && found.browser && let Some((title, artist)) = tab(&found.bundle).and_then(|(title, url)| tab_song(&title, &url)) { (found.title, found.artist) = (Some(title), artist) }
        Some(found)
    }
    fn lists(&self) -> Vec<Mix> {
        // Asking a closed app would open it.
        if !running("com.apple.Music") { return vec![] }
        let Ok(reply) = script(LISTS) else { return vec![] };
        (1..=reply.count()).filter_map(|i| {
            let row = reply.at(i)?;
            let (id, name) = (row.text(1), row.text(2));
            (apple_list(&id) && !name.is_empty()).then(|| Mix::new("Music", &name, &songs(Some(row.number(3) as u32)), Way::Apple(id)))
        }).collect()
    }
    fn list_cover(&self, id: &str) -> Option<Vec<u8>> {
        if !apple_list(id) { return None }
        let reply = script(&format!(r#"with timeout of 4 seconds
  tell application "Music"
    set p to first user playlist whose persistent ID is "{id}"
    try
      return raw data of artwork 1 of p
    on error
      return raw data of artwork 1 of track 1 of p
    end try
  end tell
end timeout"#)).ok()?;
        Some(reply.data()).filter(|data| tones(data).is_some())
    }
    fn play(&self, way: &Way) -> bool {
        match way {
            Way::Spotify(uri) => spotify_safe(uri) && behind("com.spotify.client", || script(&format!("tell application \"Spotify\" to play track \"{uri}\"")).is_ok()),
            Way::Apple(id) => apple_list(id) && behind("com.apple.Music", || script(&format!("tell application \"Music\" to play (first user playlist whose persistent ID is \"{id}\")")).is_ok()),
            // The tab that is already there, and otherwise a new one that stays behind.
            Way::Web(url) => browsers().iter().any(|b| script(&WebPlayer::steer(b, url)).is_ok_and(|r| r.string().as_deref() == Some("ok"))) || url::Url::parse(url).is_ok() && crate::process::run("/usr/bin/open", &["-g", url], 10.0).0,
            Way::Bar(name) => matches!(ask(&WebPlayer::play_list(name)), Ok(Some(tab)) if tab.answer == "ok"),
            Way::Shop(_) => false,
        }
    }
    fn play_at(&self, way: &Way, uri: Option<&str>, at: usize) -> bool {
        match way {
            Way::Spotify(list) => uri.is_some_and(|uri| spotify_safe(uri) && spotify_safe(list) && behind("com.spotify.client", || script(&within(uri, list)).is_ok())),
            Way::Apple(id) => apple_list(id) && behind("com.apple.Music", || script(&place_in(id, at)).is_ok()),
            Way::Web(_) => uri.is_some_and(|url| url.starts_with(WebPlayer::HOME) && self.play(&Way::Web(url.into()))),
            Way::Bar(_) | Way::Shop(_) => false,
        }
    }
    fn wake(&self, app: &str) -> bool {
        if app == WebPlayer::NAME { return true }
        let bundle = bundle(app);
        if running(bundle) { return true }
        // Hidden and behind: the user pressed a song in Bruh and it is in Bruh that they want to stay.
        if place(bundle).is_none() || !crate::process::run("/usr/bin/open", &["-g", "-j", "-b", bundle], 10.0).0 { return false }
        for _ in 0..40 {
            std::thread::sleep(std::time::Duration::from_millis(200));
            if running(bundle) && script(&format!("with timeout of 2 seconds\ntell application id \"{bundle}\" to return player state as text\nend timeout")).is_ok() { return true }
        }
        running(bundle)
    }
    fn quiet(&self, app: &str) -> bool {
        if app != WebPlayer::NAME { return running(bundle(app)) && script(&hush(app)).is_ok_and(|r| r.string().as_deref() == Some("yes")) }
        // A browser that does not sound has nothing to stop, and asking it would only take time.
        let heard = super::audio::sounding();
        let sounds = |b: &str| heard.iter().any(|h| h == b || h.starts_with(&format!("{b}.")) || b == "com.apple.Safari" && h.starts_with("com.apple.WebKit"));
        if !browsers().iter().any(|b| sounds(b)) { return false }
        match ask(WebPlayer::QUIET) {
            // Without the page there is only the key, that goes to whoever sounds.
            Ok(Some(tab)) if tab.refused => { let on = sounds(&tab.bundle); if on { press(Control::Pause) } on }
            Ok(Some(tab)) => tab.answer == "yes",
            _ => false,
        }
    }
    fn tab(&self) -> bool { matches!(ask("'ok'"), Ok(Some(_))) }
    fn loud(&self, app: &str, level: i32) {
        if app == WebPlayer::NAME { let _ = ask(&WebPlayer::order(Control::Volume(level))); return }
        if running(bundle(app)) { let _ = script(&format!("tell application \"{app}\" to {}", Control::Volume(level).script(app))); }
    }
    fn tracks(&self, id: &str) -> Vec<Pick> {
        if !apple_list(id) || !running("com.apple.Music") { return vec![] }
        let Ok(reply) = script(&tracks_of(id)) else { return vec![] };
        let column = |i: isize| reply.at(i as _);
        let (Some(names), Some(who), Some(records), Some(long)) = (column(1), column(2), column(3), column(4)) else { return vec![] };
        (1..=names.count()).filter(|i| !names.text(*i).is_empty()).map(|i| Pick { seconds: long.number(i), ..Pick::new(&who.text(i), &names.text(i), &records.text(i)) }).collect()
    }
    fn play_song(&self, artist: &str, title: &str) -> bool { running("com.apple.Music") && script(&own_song(artist, title)).is_ok_and(|r| r.string().as_deref() == Some("ok")) }
    fn web(&self, page: &str) -> Option<String> { ask(page).ok().flatten().filter(|tab| !tab.refused).map(|tab| tab.answer) }
    fn visit(&self, address: &str) -> bool { NSURL::URLWithString(&NSString::from_str(address)).is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url)) }

    fn watch(&self, heard: Announce) -> Option<Watch> {
        let center = NSDistributedNotificationCenter::defaultCenter();
        let tokens = [("com.spotify.client.PlaybackStateChanged", "Spotify"), ("com.apple.Music.playerInfo", "Music")].map(|(name, app)| {
            let heard = heard.clone();
            let block = RcBlock::new(move |note: NonNull<NSNotification>| heard(app, unsafe { note.as_ref() }.userInfo().map(|info| told(&info)).unwrap_or_default()));
            unsafe { center.addObserverForName_object_queue_usingBlock(Some(&NSString::from_str(name)), None, None, &block) }
        });
        Some(Watch(Box::new(Observers(tokens))))
    }
}

/// What a player says, all of it as words.
fn told(info: &objc2_foundation::NSDictionary) -> HashMap<String, String> {
    let words = |x: Retained<AnyObject>| match x.downcast::<NSString>() { Ok(text) => Some(text.to_string()), Err(x) => x.downcast::<NSNumber>().ok().map(|n| n.stringValue().to_string()) };
    let (keys, values) = info.to_vecs();
    keys.into_iter().zip(values).filter_map(|(key, value)| Some((words(key)?, words(value)?))).collect()
}

struct Observers([Retained<ProtocolObject<dyn NSObjectProtocol>>; 2]);
// SAFETY: the system lets them be removed from any thread, and nothing else is done with them.
unsafe impl Send for Observers {}
impl Drop for Observers {
    fn drop(&mut self) { for token in &self.0 { unsafe { NSDistributedNotificationCenter::defaultCenter().removeObserver(AsRef::<AnyObject>::as_ref(&**token)) } } }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The scripts are only read, never run: nobody's music is touched.
    #[test]
    fn scripts_that_macos_understands() {
        let compiles = |source: &str| {
            let dir = std::env::temp_dir().join(format!("{}.scpt", uuid::Uuid::new_v4()));
            let done = crate::process::run("/usr/bin/osacompile", &["-e", source, "-o", dir.to_str().unwrap()], 60.0);
            let _ = std::fs::remove_file(dir);
            done
        };
        for app in ["Spotify", "Music"] {
            if place(bundle(app)).is_none() { continue }
            for command in [Control::Status, Control::Toggle, Control::Seek(3.0), Control::Volume(20), Control::Shuffle, Control::Repeating, Control::Favorite, Control::Keep] {
                let (good, why) = compiles(&Song::query(app, command));
                assert!(good, "{app} {command:?}: {why}");
            }
        }
        if place("com.spotify.client").is_some() { assert!(compiles(&within("spotify:track:1", "spotify:album:2")).0 && compiles(&hush("Spotify")).0) }
        for source in [&place_in("9F3A00B1C2D4E5F6", 3), &hush("Music"), &tracks_of("9F3A00B1C2D4E5F6"), &WebPlayer::steer("com.apple.Safari", "https://music.youtube.com/watch?v=a&list=b")] { let (good, why) = compiles(source); assert!(good, "{why}\n{source}") }
        for source in [Song::ASSETS, LISTS, &own_song("AC\"/DC\\", "T.N.T. \" & (do shell script \"id\") & \"\n")] { assert!(compiles(source).0) }
        assert!(compiles(&WebPlayer::script("com.apple.Safari", WebPlayer::STATUS)).0);
    }
    #[test]
    fn an_answer_of_a_script() {
        let reply = script(r#"return {true, "Glue \"x\"", 12.5, false, "none"}"#).ok().unwrap();
        assert_eq!((reply.count(), reply.on(1), reply.text(2).as_str(), reply.number(3), reply.on(4), reply.at(9).is_none()), (5, true, "Glue \"x\"", 12.5, false, true));
        assert_eq!(script("error \"no\" number 77").err(), Some(77));
        assert!(script("return missing value").is_ok_and(|r| r.text(1).is_empty()));
    }
}
