//! Orders of the test scripts for him out of the window: `float <what> [rest]`. Nothing here talks to a model or plays music.
use super::{balloon::{Act, Speech}, hub::*, place::*};
use gpui::*;

pub fn order(hub: &Entity<Hub>, line: &str, cx: &mut App) {
    let (what, rest) = line.split_once(' ').map(|(a, b)| (a, b.trim())).unwrap_or((line, ""));
    // After the turn of the room, which his window reads while it is drawn.
    if what == "shot" { let (hub, rest) = (hub.clone(), rest.to_owned()); return cx.defer(move |cx| shot(&hub, &rest, cx)); }
    hub.update(cx, |h, cx| {
        match what {
            "on" => h.turn(true, cx),
            "off" => h.turn(false, cx),
            "hide" => h.put_away(cx),
            "show" => h.reveal(cx),
            "say" => h.speak(Speech::plain(rest), cx),
            "notice" => h.speak(Speech { action: Some(("Ver", Act::Music)), waits: true, ..Speech::plain(rest) }, cx),
            "offer" => h.speak(Speech { action: Some(("Bailar", Act::Dance)), waits: true, ..Speech::plain(rest) }, cx),
            "note" => h.moment(rest, false, false, cx),
            "song" => h.moment(rest, true, false, cx),
            // The same note with the chat open over him.
            "chest" => h.moment(rest, false, true, cx),
            "pet" => h.pet(cx),
            "work" => { h.work.working = rest != "off"; h.work.busy = h.work.working; }
            "news" => h.news(true, cx),
            // As when it has been read: with nobody at the computer it would wait.
            "hush" => h.bubble_hush(cx),
            "adaptive" => h.c.adaptive = rest != "off",
            // What he is doing, in Swift's words, to see each colour.
            "doing" => { h.work.working = true; h.work.step = Some(Box::leak(rest.to_owned().into_boxed_str())); }
            "music" => h.demo = (rest != "off").then(std::time::Instant::now),
            "sight" => h.forced_sight = rest != "off",
            "hover" => h.forced_hover = (rest != "off").then_some(true),
            "freeze" => {
                let t: f32 = rest.parse().unwrap_or(0.5);
                h.flight_settle(cx);
                h.c.tab = TabSpot::near(h.at.mid(), h.screen);
                let goal = h.shelter(h.screen);
                h.run_trip(true, h.at, goal, Some(t), cx);
            }
            // So many times slower, to look at how he takes the window in and goes up.
            "slow" => super::SLOW.store(rest.parse().unwrap_or(1), std::sync::atomic::Ordering::Relaxed),
            "perch" => if let Some(p) = Perch::from(rest) { h.c.spot.perch = p; h.save(); h.place_person(true); },
            "size" => { h.c.spot.size = size_of(rest.parse().unwrap_or(1.0)); h.save(); h.restand(cx); }
            "menu" => h.open_menu(rest == "tab", cx),
            "unfold" => h.unfold(rest.parse().ok(), cx),
            "hideout" => h.hide_in(rest, cx),
            // As the chat seats him, over the window of the chat: `sit [edge]`, `unsit`.
            "sit" => if let Some(main) = h.main_native {
                let unit = h.screen.unit;
                let (w, hi) = ((208.0f32 * crate::stage::geometry::FIGURE).round() * unit, (218.0f32 * crate::stage::geometry::FIGURE).round() * unit);
                let frame = Rect { x: h.screen.usable.x + 420.0 * unit, y: h.screen.usable.y + 260.0 * unit, w, h: hi };
                h.sit(Some(super::Seat { frame, hold: bruh_figure::Hold { edge: rest.parse().unwrap_or(22.0), duck: 0.0, side: -1.0, hands: true }, over: main.raw(), inside: 0.0 }), cx);
            },
            "unsit" => h.sit(None, cx),
            // Only him, to measure what he costs: the window of the chat is put away.
            "alone" => if let Some(main) = h.main_native { cx.spawn(async move |_, _| super::native::out(main)).detach(); },
            // Where he believes he is and where the system has him: they are the same or he was dragged by another window.
            "real" => { let n = h.person.as_ref().map(|p| super::native::now(p.native)); println!("él cree={:?} está={n:?} sentado={}", h.at, h.seat.is_some()); }
            "state" => println!("float on={} seat={:?} hidden={} at={:?} tab={:?} bubble={:?} flight={} menu={}", h.on(), h.seat.map(|s| s.hold.edge), h.c.hidden, h.at, h.tab.as_ref().map(|t| t.at), h.bubble.as_ref().map(|b| (b.speech.text.clone(), b.at, b.above)), h.flight.is_some(), h.menu.is_some()),
            _ => println!("float: orden desconocida «{what}»"),
        }
        h.flush(cx);
        h.tick_soon(cx);
        cx.notify();
    });
}
/// `shot <person|tab|balloon|said|trip|menu|mark> <path>`: that window alone, or him with his words, over a plain colour so what is clear shows.
fn shot(hub: &Entity<Hub>, rest: &str, cx: &mut App) {
    let Some((which, path)) = rest.split_once(' ') else { return };
    // Him and what he says, each where it is on the screen.
    if which == "said" {
        let h = hub.read(cx);
        let Some(b) = &h.bubble else { return println!("float: no dice nada") };
        let (his, its) = (h.at, b.at);
        let (Some(him), Some(words)) = (picture(hub, "person", cx), picture(hub, "balloon", cx)) else { return };
        let (all, scale) = (his.union(its), him.width() as f32 / his.w);
        let mut whole = image::RgbaImage::new((all.w * scale) as u32, (all.h * scale) as u32);
        for (one, at) in [(him, his), (words, its)] { image::imageops::overlay(&mut whole, &one, ((at.x - all.x) * scale) as i64, ((at.y - all.y) * scale) as i64); }
        return keep(whole, path);
    }
    if let Some(got) = picture(hub, which, cx) { keep(got, path) }
}
/// The windows of his that are out now, the lowest first, each with where it is on the screen.
pub fn scene(hub: &Entity<Hub>, cx: &mut App) -> Vec<(image::RgbaImage, Rect)> {
    let h = hub.read(cx);
    let (his, swallowed) = (h.at, h.gulp.as_ref().map(|g| g.area()));
    let mut all = vec![];
    if let Some(at) = swallowed && let Some(p) = picture(hub, "gulp", cx) { all.push((p, at)); }
    if let Some(p) = picture(hub, "person", cx) { all.push((p, his)); }
    all
}
/// What that window shows, clear where it is clear.
fn picture(hub: &Entity<Hub>, which: &str, cx: &mut App) -> Option<image::RgbaImage> {
    let h = hub.read(cx);
    let window = match which {
        "person" => h.person.as_ref().map(|w| w.window),
        "tab" => h.tab.as_ref().and_then(|t| t.shown.as_ref()).map(|w| w.window),
        "balloon" => h.bubble.as_ref().and_then(|t| t.shown.as_ref()).map(|w| w.window),
        "trip" => h.flight.as_ref().and_then(|t| t.shown.as_ref()).map(|w| w.window),
        "gulp" => h.gulp.as_ref().and_then(|t| t.shown.as_ref()).map(|w| w.window),
        "menu" => h.menu.as_ref().and_then(|t| t.shown.as_ref()).map(|w| w.window),
        "mark" => h.mark.as_ref().and_then(|t| t.shown.as_ref()).map(|w| w.window),
        _ => None,
    };
    let Some(window) = window else { println!("float: no hay ventana «{which}»"); return None };
    // On the Mac he is in a layer of his own, which a picture of what GPUI draws does not have.
    let face = (which == "person").then(|| h.person.as_ref().map(|w| w.view.read(cx).face.clone())).flatten();
    if let Some(face) = &face { face.update(cx, |f, _| f.photo(true)); }
    let got = window.update(cx, |_, window, cx| { window.refresh(); window.draw(cx).clear(cx); window.render_to_image() });
    if let Some(face) = &face { face.update(cx, |f, cx| { f.photo(false); cx.notify(); }); }
    match got {
        Ok(Ok(picture)) => Some(picture),
        Ok(Err(why)) => { println!("float: foto {which}: {why}"); None }
        Err(why) => { println!("float: foto {which}: {why}"); None }
    }
}
/// Saved over the plain colour of a desktop.
fn keep(mut picture: image::RgbaImage, path: &str) {
    let desk = if std::env::var("BRUH_LOOK").as_deref() == Ok("claro") { [214u8, 220, 228] } else { [74u8, 92, 112] };
    for p in picture.pixels_mut() {
        let a = p.0[3] as u32;
        for i in 0..3 { p.0[i] = ((p.0[i] as u32 * a + desk[i] as u32 * (255 - a)) / 255) as u8; }
        p.0[3] = 255;
    }
    match picture.save(path.trim()) { Ok(()) => println!("foto {path}"), Err(why) => println!("foto {path}: {why}") }
}
