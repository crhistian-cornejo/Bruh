//! The places: landscapes behind the window, light with grain, the loops of waiting and the welcome.
//!
//! For the other parts: `backdrop` (what is behind the big window or a card) and `ground` (what a chat puts under itself),
//! `dither` (the dot matrix of work in progress and the colours of each agent), `loops` (the matrix of an answer on its way,
//! the spinner and the shimmering text), `disintegrate` (a card that breaks into dust) and `emblem`.
mod backdrop;
// For the other parts to use; here only the script shows them.
#[cfg_attr(not(feature = "puppet"), allow(dead_code))]
pub mod dither;
#[cfg_attr(not(feature = "puppet"), allow(dead_code))]
pub mod disintegrate;
pub(crate) use bruh_ui::beat;
#[cfg_attr(not(feature = "puppet"), allow(dead_code))]
pub mod emblem;
pub(crate) mod cloth;
mod illustration;
pub(crate) use illustration::{Illustration, Scene};
#[cfg_attr(not(feature = "puppet"), allow(dead_code))]
pub mod loops;
pub(crate) mod grain;
mod letters;
pub(crate) mod looks;
mod news;
mod onboarding;
mod photo;
mod place;
pub(crate) mod power;
mod press;
mod sea;
mod splash;
mod splash_silk;
mod welcome;

use crate::{look::Look, room::Room};
use bruh_core::{desk::Status, store};
use bruh_system::prefs::Prefs;
use gpui::{prelude::*, *};
use gpui_component::{Root, Theme};
pub use place::{Backdrop, Scheme, colours};
use place::{Choice, hsla};

/// Current user-chosen light/dark appearance scheme.
pub fn current_backdrop(cx: &App) -> Backdrop { cx.try_global::<Kept>().map_or(Backdrop::Natural, |k| k.choice.backdrop) }
pub fn current_scheme(cx: &App) -> Scheme {
    cx.try_global::<Kept>().map_or(Scheme::System, |k| k.choice.scheme)
}
use std::{sync::mpsc::{Sender, channel}, time::{Duration, Instant}};

/// What is chosen, for the whole app.
pub struct Kept { pub choice: Choice, pub dark: bool, pub prefs: Prefs, write: Sender<Choice>, views: Vec<WeakEntity<backdrop::Backdrop>>, beams: [Option<Entity<backdrop::Beam>>; 2], card: bool }
impl Global for Kept {}

/// Only to read it. Asking for it to change it draws every background again, even when nothing changes: what is called while
/// drawing reads it here, or the window would never rest.
fn kept(cx: &mut App) -> &Kept {
    if !cx.has_global::<Kept>() {
        // Read once, before the window exists; it is written from a thread of its own.
        let prefs = Prefs::at(store::home().join("aspecto.json"));
        let (write, asked) = channel::<Choice>();
        let file = prefs.clone();
        std::thread::spawn(move || while let Ok(mut choice) = asked.recv() { while let Ok(newer) = asked.try_recv() { choice = newer; } choice.write(&file); });
        cx.set_global(Kept { choice: Choice::read(&prefs), dark: true, prefs, write, views: Vec::new(), beams: [None, None], card: true });
    }
    cx.global::<Kept>()
}
fn change(cx: &mut App) -> &mut Kept { kept(cx); cx.global_mut::<Kept>() }

/// Changes what is chosen; `keep` writes it too.
pub fn choose(keep: bool, window: &mut Window, cx: &mut App, with: impl FnOnce(&mut Choice)) {
    let k = change(cx);
    let before = k.choice;
    with(&mut k.choice);
    let now = k.choice;
    if keep { let _ = k.write.send(now); }
    if now.solid != before.solid { material(now, k.card, window); }
    if (now.scheme, now.backdrop, now.solid) != (before.scheme, before.backdrop, before.solid) {
        if now.scheme != before.scheme { appearance(now.scheme); }
        crate::look::dress(Some(window), cx);
    }
    cx.refresh_windows();
}

/// The menus, the dialogs and the page of the browser follow the choice too.
fn appearance(scheme: Scheme) {
    // With a script the look comes from outside, and the glass has to follow it.
    let scheme = match std::env::var("BRUH_LOOK").as_deref() { Ok("oscuro") => Scheme::Dark, Ok(_) => Scheme::Light, Err(_) => scheme };
    #[cfg(target_os = "macos")]
    // SAFETY: called on the main thread, where the window is; a nil appearance is «as the computer».
    unsafe {
        use objc2::{class, msg_send, runtime::AnyObject};
        let name: Option<&std::ffi::CStr> = match scheme { Scheme::System => None, Scheme::Light => Some(c"NSAppearanceNameAqua"), Scheme::Dark => Some(c"NSAppearanceNameDarkAqua") };
        let look: *mut AnyObject = match name {
            Some(name) => { let name: *mut AnyObject = msg_send![class!(NSString), stringWithUTF8String: name.as_ptr()]; msg_send![class!(NSAppearance), appearanceNamed: name] }
            None => std::ptr::null_mut(),
        };
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, setAppearance: look];
    }
    // On Windows everything of the window is drawn here, so the colours are enough.
    #[cfg(windows)]
    let _ = scheme;
}

/// Glass lets the desktop show through, blurred; solid is the plain colour of the window.
fn material(choice: Choice, card: bool, window: &mut Window) {
    // On the Mac the glass is ours, with the outline of the card (stage/native.rs). The one of GPUI is the whole rectangle of the window
    // and would show around it.
    if cfg!(target_os = "macos") { return; }
    // On Windows the blur fills the whole rectangle too, corners and all: behind the card there is nothing.
    window.set_background_appearance(if card { WindowBackgroundAppearance::Transparent } else if choice.solid { WindowBackgroundAppearance::Opaque } else { WindowBackgroundAppearance::Blurred });
}

/// The user's picture, copied in so that it stays when the original moves or goes.
fn picture_file() -> std::path::PathBuf { store::home().join("fondo") }

// MARK: Colours

/// The theme of the engraved land today: the one chosen, or the one of what is celebrated.
pub fn landscape(cx: &mut App) -> crate::landscape::Landscape { kept(cx).choice.land(crate::landscape::feast::today()) }
/// Whether the engraved land stays softly behind an active conversation.
pub fn landscape_in_chat(cx: &App) -> bool { cx.try_global::<Kept>().is_none_or(|k| k.choice.landscape_in_chat) }

/// Light or dark, by what was chosen. `system` is what the computer says.
pub fn dark(system: bool, cx: &mut App) -> bool {
    let k = kept(cx);
    let (was, now) = (k.dark, match k.choice.scheme { _ if std::env::var_os("BRUH_LOOK").is_some() => system, Scheme::System => system, Scheme::Light => false, Scheme::Dark => true });
    if now != was { change(cx).dark = now; }
    now
}
/// The colours of the panel over what was chosen: the card solid, the greys made of the ink so that they can be read.
pub fn dress(l: &mut Look, cx: &mut App) {
    let k = kept(cx);
    tone(l, k.choice.backdrop, k.dark, k.choice.solid);
}
/// The least ink a grey has to carry to be read over this ground, from the share it would like.
fn enough(ink: u32, ground: u32, from: f64, least: f64) -> f32 {
    (0..).map(|n| from + n as f64 * 0.02).take_while(|t| *t < 1.0).find(|t| place::contrast(place::mix(ground, ink, *t), ground) >= least).unwrap_or(1.0) as f32
}
/// How much ink the two greys carry over a scene: under the words there can be a moon or a dark wood.
const GREYS: (f32, f32) = (0.90, 0.80);
fn tone(l: &mut Look, backdrop: Backdrop, dark: bool, solid: bool) {
    // Among words it has to be read as they are: farther from the paper than the light of what shines.
    let controls = if backdrop.place().is_some() { Backdrop::Natural } else { backdrop };
    l.hue = { let c = place::fit(controls.light(dark), dark); hsla(if dark { place::mix(c, 0xFFFFFF, 0.3) } else { c }) };
    let white = 0xFFFFFF;
    // Over the glass or over a background, the bar only takes a breath of the ink.
    l.rail = l.ink.opacity(0.028);
    let (soft, faint) = match backdrop {
        Backdrop::Natural => return,
        // Its colours are not known: the panel keeps its own, and the greys are read over whatever there is.
        Backdrop::Picture(_) => { (l.soft, l.faint) = (l.ink.opacity(0.84), l.ink.opacity(0.7)); return; }
        Backdrop::Palette(i) => {
            let [top, foot] = place::PALETTES[i].ground(dark);
            let mid = place::mix(top, foot, 0.5);
            (l.paper, l.card) = (hsla(mid), hsla(place::mix(mid, white, if dark { 0.07 } else { 0.55 })));
            let (ink, under) = (if dark { 0xECECEC } else { 0x1B1B1B }, closest(backdrop, dark));
            for c in [&mut l.hue, &mut l.good, &mut l.bad, &mut l.wait] { *c = legible(*c, hsla(under), dark); }
            (enough(ink, under, 0.72, 5.5), enough(ink, under, 0.62, 4.5))
        }
        Backdrop::Theme(i) => {
            let t = place::THEMES[i].tones(dark);
            l.ink = hsla(t.text());
            (l.paper, l.card) = (hsla(t.ground), hsla(place::mix(t.ground, t.text(), 0.07)));
            // The foot is where its own colour gets closest to the words.
            let under = closest(backdrop, dark);
            l.hue = legible(l.hue, hsla(under), dark);
            (enough(t.text(), under, 0.78, 5.5), enough(t.text(), under, 0.66, 4.5))
        }
        Backdrop::Place(p) => {
            // Keep Natural's surfaces. Only text drawn directly on the artwork needs more contrast.
            for c in [&mut l.hue, &mut l.good, &mut l.bad, &mut l.wait] { *c = legible(*c, hsla(p.reach(dark)), dark); }
            (l.soft, l.faint) = (l.ink.opacity(GREYS.0), l.ink.opacity(GREYS.1));
            return;
        }
    };
    // A step over the ground: it belongs to the background and still stands out. By day a palette lets the glass through, which darkens
    // it, so what floats starts from its deeper end: from the middle it looked white.
    let base = match backdrop { Backdrop::Palette(i) if !dark && !solid => place::PALETTES[i].ground(dark)[1], _ => ground_of(backdrop, dark).expect("only the plain panel and a picture have none, and they left above") };
    l.float = hsla(place::mix(base, white, if dark { 0.06 } else { 0.16 }));
    if !dark && !matches!(backdrop, Backdrop::Theme(_)) { l.card = l.float; }
    // By night the ground itself, as the chat beside it: what floats over the code has to stand out from it. By day, a little lighter.
    l.sheet = if dark { l.paper } else { crate::feel::tint(l.float, gpui::white(), 0.4) };
    (l.soft, l.faint, l.line, l.lift) = (l.ink.opacity(soft), l.ink.opacity(faint), l.ink.opacity(0.11), l.ink.opacity(0.08));
    l.rail = l.ink.opacity(0.028);
}
/// The controls borrowed take the colour of the background too.
pub fn theme(cx: &mut App) {
    let k = kept(cx);
    let (backdrop, dark) = (k.choice.backdrop, k.dark);
    crate::typing::effort::tinted(matches!(backdrop, Backdrop::Palette(_) | Backdrop::Theme(_)).then(|| backdrop.light(dark)));
    let Some(accent) = backdrop.accent(dark) else { return };
    let link = if let Backdrop::Theme(i) = backdrop { let t = place::THEMES[i].tones(dark); place::readable(t.accent, nearest(backdrop, dark), 4.5) } else { place::mix(accent, if dark { 0xFFFFFF } else { 0 }, if dark { 0.36 } else { 0.2 }) };
    let link = place::readable(link, nearest(backdrop, dark), 4.5);
    Theme::update(cx, |t| {
        let c = &mut t.colors;
        (c.primary, c.primary_foreground, c.ring) = (hsla(accent), white(), hsla(accent).opacity(0.5));
        (c.link, c.caret) = (hsla(link), hsla(accent));
    });
}
/// The fill and the words of the button that is expected: the colour of the background, or the ink.
pub fn main_colours(cx: &App) -> (Hsla, Hsla) { main_colours_of(&Look::of(cx), cx) }
/// The same over a look that is still being made.
pub fn main_colours_of(l: &Look, cx: &App) -> (Hsla, Hsla) {
    let accent = cx.try_global::<Kept>().and_then(|k| k.choice.backdrop.accent(k.dark));
    accent.map_or((l.ink, l.paper), |a| (hsla(a), white()))
}
/// What is chosen or expected where the system would put its own colour: the one of the background, when it has one.
pub fn accent(cx: &App) -> Hsla {
    let own = cx.try_global::<Kept>().and_then(|k| k.choice.backdrop.accent(k.dark));
    own.map_or_else(|| crate::terminal::accents(Look::of(cx).paper.l < 0.5).0, hsla)
}
/// The colour of the background the user chose, when it has one.
pub fn chosen(cx: &App) -> Option<Hsla> { cx.try_global::<Kept>().and_then(|k| k.choice.backdrop.accent(k.dark)).map(hsla) }
/// The accent of the theme for a thin line in the bar: the one of the background, or the one of the words when it has none.
pub fn thread(cx: &App) -> Hsla { cx.try_global::<Kept>().and_then(|k| k.choice.backdrop.accent(k.dark)).map_or(Look::of(cx).hue, hsla) }
fn hex(c: Hsla) -> u32 {
    let c: Rgba = c.into();
    [c.r, c.g, c.b].into_iter().fold(0, |all, v| all << 8 | (v.clamp(0.0, 1.0) * 255.0).round() as u32)
}
/// A colour of the code over the sheet of the background, which is read no worse than over the plain one it was made for.
pub fn legible(colour: Hsla, sheet: Hsla, dark: bool) -> Hsla {
    let (own, under, plain) = (hex(colour), hex(sheet), if dark { 0x1E1E1E } else { 0xFFFFFF });
    if under == plain { return colour; }
    let least = place::contrast(own, plain).min(4.5);
    if place::contrast(own, under) >= least { colour } else { hsla(place::readable(own, under, least)).opacity(colour.a) }
}
/// The translucent code block moves the worst background a little closer to the ink.
/// Some syntax colours already fall short on plain paper, so give them an absolute minimum here.
fn code_over(colour: Hsla, backdrop: Backdrop, dark: bool) -> Hsla {
    let ink = if dark { 0xECECEC } else { 0x1B1B1B };
    let ground = place::mix(nearest(backdrop, dark), ink, crate::cards::code::TINT as f64);
    hsla(place::readable(hex(colour), ground, 4.5)).opacity(colour.a)
}
/// What is nearest to the ink of all there can be behind the words: the top of a wash by night, its foot by day.
fn nearest(backdrop: Backdrop, dark: bool) -> u32 {
    match backdrop {
        Backdrop::Place(p) => p.reach(dark),
        // Its colours are not known: as over a scene.
        Backdrop::Picture(_) => place::reach(dark),
        _ => {
            let [a, b] = backdrop.wash(dark).unwrap_or(place::plain_wash(dark));
            if (place::light(a) > place::light(b)) == dark { a } else { b }
        }
    }
}
/// The same with the frame, whose bar has words too.
fn closest(backdrop: Backdrop, dark: bool) -> u32 {
    let (page, [frame, _]) = (nearest(backdrop, dark), frame_of(backdrop, dark));
    if (place::light(frame) > place::light(page)) == dark { frame } else { page }
}
pub fn over_scene(colour: Hsla, cx: &App) -> Hsla {
    match cx.try_global::<Kept>() { Some(k) => code_over(colour, k.choice.backdrop, k.dark), None => colour }
}
/// The colour of the light of a message by day, for what is always white.
pub fn daylight(cx: &App) -> Hsla { hsla(cx.try_global::<Kept>().map_or(Backdrop::Natural, |k| k.choice.backdrop).light(false)) }
/// The same, for what reads over the sheet of the window: by night it is the one of the night.
pub fn reading(cx: &App) -> Hsla { let c = cx.try_global::<Kept>().map_or_else(|| hsla(Backdrop::Natural.light(false)), |k| hsla(k.choice.backdrop.light(k.dark))); let dark = Look::of(cx).paper.l < 0.5; Hsla { l: if dark { c.l.max(0.68) } else { c.l.min(0.62) }, a: 1.0, ..c } }
/// `windowBackgroundColor` of macOS in the light chosen.
fn window_colour(cx: &App) -> Hsla { hsla(if cx.try_global::<Kept>().is_none_or(|k| k.dark) { 0x1E1E1E } else { 0xFFFFFF }) }
/// The ground of a backdrop, the one its panels are dressed with; the plain panel and a picture have none.
fn ground_of(backdrop: Backdrop, dark: bool) -> Option<u32> {
    match backdrop {
        Backdrop::Palette(i) => { let [top, foot] = place::PALETTES[i].ground(dark); Some(place::mix(top, foot, 0.5)) }
        Backdrop::Theme(i) => Some(place::THEMES[i].tones(dark).ground),
        Backdrop::Place(p) => Some(p.ground(dark)),
        Backdrop::Natural | Backdrop::Picture(_) => None,
    }
}
#[cfg(test)]
pub fn backdrop_of(key: &str) -> Backdrop { Backdrop::from_key(key) }
/// The same colours for the phone, by day and by night. A palette has no accent of its own here, so it gives the hue of its
/// light, as strong as white needs to be read over it.
pub fn phone_theme(backdrop: Backdrop) -> Option<bruh_link::words::Theme> {
    let tone = |dark| ground_of(backdrop, dark).map(|ground| {
        let light = backdrop.light(dark);
        let accent = if matches!(backdrop, Backdrop::Palette(_)) { place::fit(light, dark) } else { light };
        bruh_link::words::Tone { accent: Some(accent), ground: Some(ground) }
    });
    Some(bruh_link::words::Theme { light: tone(false)?, dark: tone(true)? })
}
/// The frame around the page with the bar in it, and the fine line between both. A theme or a palette gives it its own colour, a step
/// from the one of the page; over a landscape or a picture it stays plain, as every other surface.
fn frame_of(backdrop: Backdrop, dark: bool) -> [u32; 2] {
    let (ground, ink) = match backdrop {
        Backdrop::Theme(i) => (place::THEMES[i].wash(dark)[0], place::THEMES[i].tones(dark).text()),
        Backdrop::Palette(i) => { let [top, foot] = place::PALETTES[i].ground(dark); (if dark { foot } else { place::mix(top, foot, 0.3) }, if dark { 0xECECEC } else { 0x1B1B1B }) }
        _ => return if dark { [0x171719, 0x2b2b2f] } else { [0xf3f3f5, 0xe2e2e5] },
    };
    let frame = if dark { place::mix(ground, 0, 0.26) } else { place::mix(ground, ink, 0.04) };
    [frame, place::mix(frame, ink, 0.10)]
}
fn framed(cx: &App) -> [u32; 2] {
    cx.try_global::<Kept>().map_or_else(|| frame_of(Backdrop::Natural, Look::of(cx).paper.l < 0.5), |k| frame_of(k.choice.backdrop, k.dark))
}
pub fn shell_chrome(cx: &App) -> Hsla { hsla(framed(cx)[0]) }
pub fn shell_line(cx: &App) -> Hsla { hsla(framed(cx)[1]) }
/// The ground of the page with a theme or a palette, from top to foot: for a page that paints its own. None with any other background.
pub fn page_wash(cx: &App) -> Option<[Hsla; 2]> { cx.try_global::<Kept>().and_then(|k| k.choice.backdrop.wash(k.dark)).map(|w| w.map(hsla)) }
/// The fill and the line of the row that is open in the bar: by day a sheet over the frame, of the colour of the theme when it has one.
pub fn picked(cx: &App) -> (Hsla, Hsla) {
    let l = Look::of(cx);
    if !crate::interface::new() { return (l.ink.opacity(0.09), transparent_black()); }
    if l.paper.l < 0.5 { (l.ink.opacity(0.11), l.ink.opacity(0.14)) } else if page_wash(cx).is_some() { (l.float, l.ink.opacity(0.10)) } else { (white(), hsla(0xe5e5e7)) }
}
/// What is under the page before its background is printed, in the same colours: otherwise it would come in from white, or from the
/// black of a window with no glass. None where what is behind the window has to show through.
pub fn page_ground(framed: bool, cx: &App) -> Option<Background> {
    let (choice, dark) = cx.try_global::<Kept>().map_or((Choice::default(), Look::of(cx).paper.l < 0.5), |k| (k.choice, k.dark));
    let wash = choice.backdrop.wash(dark).or((choice.backdrop == Backdrop::Natural && choice.solid).then(|| place::plain_wash(dark)));
    if !framed && !choice.solid { return None; }
    match wash {
        Some([top, foot]) => Some(linear_gradient(180.0, linear_color_stop(hsla(top), 0.0), linear_color_stop(hsla(foot), 1.0))),
        None if choice.backdrop == Backdrop::Natural => Some(Look::of(cx).paper.into()),
        None => ground_of(choice.backdrop, dark).map(|c| hsla(c).into()),
    }
}
/// What a chat puts under itself (`ChatGround`): over plain glass the text needs some of the colour of the window; over
/// anything painted, nothing.
pub fn ground(cx: &App) -> Hsla {
    match cx.try_global::<Kept>() {
        Some(k) if k.choice.backdrop != Backdrop::Natural || k.choice.solid => transparent_black(),
        _ => window_colour(cx).opacity(0.64),
    }
}
/// What is under everything in the small chat. Where the system puts no glass with its outline, a card of the colour of the window.
pub fn card_ground(cx: &App) -> Hsla { if cfg!(target_os = "macos") { ground(cx) } else { window_colour(cx) } }
/// What the outline of the small chat leaves out all round its window: nothing that floats in it may go there.
pub fn rim(cx: &App) -> f32 { if cx.try_global::<Kept>().is_some_and(|k| k.card) { crate::stage::geometry::rim() } else { 0.0 } }
/// The window became the small chat or the big one.
pub fn shaped(card: bool, window: &mut Window, cx: &mut App) {
    if kept(cx).card == card { return; }
    let k = change(cx);
    k.card = card;
    material(k.choice, card, window);
}
/// What goes under the field of the chat and what is joined to it: a breath of the ink over whatever is behind, as strong as asked, and a
/// solid colour over a landscape or a picture, whose shapes would show through.
pub fn field(strength: f32, cx: &App) -> Hsla {
    let k = cx.try_global::<Kept>();
    if on_place(cx) { return Look::of(cx).card; }
    let plate = k.and_then(|k| match k.choice.backdrop { Backdrop::Picture(_) => Some(if k.dark { 0x2A2A2A } else { 0xFAFAFA }), _ => None });
    let (plain, over) = (Look::of(cx).ink.opacity(strength), OVER_LAND.get());
    if over > 0.0 && plate.is_none() { 
        // The breath of ink over a sheet of the window's own colour, or of the theme's, that comes and goes: mixing the two colours would go through a dark grey.
        let (ink, sheet) = (gpui::Rgba::from(plain), gpui::Rgba::from(if page_wash(cx).is_some() { Look::of(cx).float } else { window_colour(cx) }));
        let (a, b) = (ink.a, over * (1.0 - ink.a));
        let mix = |i: f32, s: f32| (i * a + s * b) / (a + b);
        return gpui::Rgba { r: mix(ink.r, sheet.r), g: mix(ink.g, sheet.g), b: mix(ink.b, sheet.b), a: a + b }.into();
    }
    plate.map_or(plain, hsla)
}
thread_local!(static OVER_LAND: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) });
/// While the field of a new chat stands in the middle the engraved land runs behind it, and has to be hidden: from 0 to 1.
pub fn over_land(share: f32) { OVER_LAND.set(share); }
/// The line around the field: with something written it takes the colour of the landscape, as the button does.
pub fn edge(written: bool, cx: &App) -> Option<Hsla> { cx.try_global::<Kept>().filter(|_| written).and_then(|k| k.choice.backdrop.accent(k.dark)).map(|c| hsla(c).opacity(0.55)) }
/// Under what is read line by line: changes, the terminal, the web.
#[allow(dead_code)]
pub fn dense(cx: &App) -> Hsla { window_colour(cx).opacity(0.9) }
/// The scene already sets the weakest readable ink. Do not dim it a second time on inactive rows.
pub fn on_place(cx: &App) -> bool { cx.try_global::<Kept>().is_some_and(|k| k.choice.backdrop.place().is_some()) }
pub fn quiet_ink(l: &Look, cx: &App) -> Hsla { if on_place(cx) { l.faint } else { l.ink.opacity(0.55) } }
/// A landscape or the user's picture is up: what is drawn for its own sake keeps out of the way.
pub fn pictured(cx: &App) -> bool { cx.try_global::<Kept>().is_some_and(|k| matches!(k.choice.backdrop, Backdrop::Place(_) | Backdrop::Picture(_))) }
/// What goes under a bar of names while the user's picture is behind: the same picture far out of focus, with much of the ground
/// over it. Its shapes ran under small words and took them away. Whatever else is behind is already calm there.
pub fn haze(cx: &App) -> Option<AnyElement> {
    cx.try_global::<Kept>().filter(|k| matches!(k.choice.backdrop, Backdrop::Picture(_)))
        .map(|k| crate::frost::veil(30.0, hsla(place::plain(k.dark)).opacity(if k.dark { 0.42 } else { 0.55 }), 0.0).into_any_element())
}
/// Whether what is behind covers the window whole: then nobody sees the glass, and its blur can rest.
#[allow(dead_code)]
pub fn covers(cx: &App) -> bool { cx.try_global::<Kept>().is_some_and(|k| k.choice.solid || matches!(k.choice.backdrop, Backdrop::Place(_) | Backdrop::Picture(_))) }

// MARK: The window

/// What this part keeps in the window.
#[derive(Default)]
pub struct State {
    welcome: Option<WindowHandle<welcome::Welcome>>,
    splash: Option<WindowHandle<splash::Splash>>,
    opening_splash: bool,
    news: news::State,
    pub(crate) onboarding: Option<Entity<onboarding::Onboarding>>,
    main_window: Option<AnyWindowHandle>,
    backdrop: Option<Entity<backdrop::Backdrop>>,
    looks: Option<Entity<looks::Looks>>, above: Option<Entity<looks::Above>>,
    /// The last message of the user and how each conversation was, to light the background when one leaves or an answer comes.
    mine: [Option<String>; 2],
    /// The last one that had its light: coming back to its conversation does not light it again.
    lit: Option<String>,
    was: Vec<(String, Status)>,
    /// The ones that were answered out of sight, and since when their row says it.
    answered: std::collections::HashMap<String, (u64, Option<Instant>)>,
    turn: u64,
    #[cfg(feature = "puppet")]
    shown: Option<AnyView>,
}

#[cfg(target_os = "macos")]
fn system_reduces_motion() -> bool {
    use objc2::{class, msg_send, runtime::AnyObject};
    // SAFETY: read-only NSWorkspace query on the application's main thread.
    unsafe {
        let workspace: *mut AnyObject = msg_send![class!(NSWorkspace), sharedWorkspace];
        msg_send![workspace, accessibilityDisplayShouldReduceMotion]
    }
}

#[cfg(windows)]
fn system_reduces_motion() -> bool {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *mut i32, flags: u32) -> i32;
    }
    let mut animate = 1;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes a BOOL to the supplied address.
    unsafe { SystemParametersInfoW(0x1042, 0, &mut animate, 0) != 0 && animate == 0 }
}

/// Once, with the window just made.
pub fn start(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    #[cfg(any(target_os = "macos", windows))]
    if !crate::notch::scripted() {
        cx.set_reduce_motion(system_reduces_motion());
        cx.observe_window_activation(window, |_, window, cx| {
            if window.is_window_active() {
                let still = system_reduces_motion();
                if cx.reduce_motion() != still { cx.set_reduce_motion(still); }
            }
        }).detach();
    }
    let choice = kept(cx).choice;
    room.remote.theme(phone_theme(choice.backdrop));
    cx.observe_global::<Kept>(|room, cx| { let chosen = cx.global::<Kept>().choice.backdrop; room.remote.theme(phone_theme(chosen)); }).detach();
    if choice.scheme != Scheme::System || std::env::var_os("BRUH_LOOK").is_some() { appearance(choice.scheme); }
    #[cfg(target_os = "macos")]
    { looks::desktop::watch(cx); looks::desktop::follow_grain(cx); }
    material(choice, true, window);
    if !kept(cx).card { change(cx).card = true; }
    // The borrowed root, made after this, would paint its own colour over the glass.
    window.defer(cx, |window, cx| if let Some(Some(root)) = window.root::<Root>() { root.update(cx, |root, cx| { root.style().background = Some(transparent_black().into()); cx.notify(); }) });
    room.parts.scenery.main_window = Some(window.window_handle());
    room.parts.scenery.was = statuses(room);
    room.parts.scenery.mine = [last_mine(room, room.chat.as_deref()).map(|m| m.0), None];
    // Start Splash once on genuine first launch (or when BRUH_SPLASH=1 / --splash / --onboarding requests it),
    // never interrupting users who already have conversations or automated puppet scripts.
    // Once the window is up and still: a background asked for later finds the press ready.
    let ready = cx.background_executor().timer(std::time::Duration::from_millis(1200));
    cx.background_executor().spawn(async move { ready.await; press::warm(); }).detach();
    let force_onboarding = std::env::var_os("BRUH_ONBOARDING").is_some_and(|v| v != "0") || std::env::args().any(|a| a == "--onboarding");
    let forced = force_onboarding || std::env::var_os("BRUH_SPLASH").is_some_and(|v| v != "0") || std::env::args().any(|a| a == "--splash");
    let scripted = cfg!(feature = "puppet") && std::env::var_os("BRUH_SCRIPT").is_some();
    let preview_news = std::env::var("BRUH_NEWS").ok().and_then(|n| n.parse().ok()).filter(|n| *n > 0);
    room.parts.scenery.news = news::State::start(scripted, preview_news);
    let seen_splash = kept(cx).prefs.on("splashed", false);
    let seen = kept(cx).prefs.on("welcomed", false);
    let talked = room.desk.read(|s| s.chats.iter().any(|c| !c.items.is_empty()));
    let pending = kept(cx).prefs.get::<usize>("welcomeStep").is_some();
    let fresh = !seen && (!talked || pending);
    if forced {
        splash(room, force_onboarding || fresh, None, cx);
    } else if !scripted {
        if automatic_intro(seen_splash, seen, talked, pending, cx.reduce_motion()) {
            splash(room, true, None, cx);
        } else {
            if !seen_splash { splashed(cx); }
            if fresh { welcome(room, window, cx); } else if !seen { welcomed(cx); }
        }
    }
}

fn automatic_intro(splashed: bool, welcomed: bool, talked: bool, pending: bool, still: bool) -> bool {
    !(splashed || welcomed || talked || pending || still)
}

/// Shows the window-sized start splash, either once on first launch or on demand from Settings.
pub fn splash(room: &mut Room, then_welcome: bool, size_override: Option<(f32, f32)>, cx: &mut Context<Room>) {
    if let Some(open) = room.parts.scenery.splash && open.update(cx, |_, window, _| window.activate_window()).is_ok() { return; }
    if room.parts.scenery.opening_splash { return; }
    room.parts.scenery.opening_splash = true;
    crate::float::veil(room, true, cx);
    let me = cx.weak_entity();
    let main_window = room.parts.scenery.main_window;
    let screen = splash::active_screen();
    let frame = crate::stage::intro_frame(room, screen);
    let opening = splash::open(screen, frame, me, main_window, then_welcome, size_override, cx);
    cx.spawn(async move |room, cx| {
        let opened = opening.await;
        let _ = room.update(cx, |room, cx| {
            room.parts.scenery.opening_splash = false;
            match opened {
                Ok(window) => room.parts.scenery.splash = Some(window),
                Err(_) => crate::float::veil(room, false, cx),
            }
            cx.notify();
        });
    }).detach();
}
/// Replays the complete first-launch experience (window-sized silk splash -> morph into
/// blurred in-app onboarding -> side-notch to humanoid arrival) without altering existing chats.
pub fn replay_intro(room: &mut Room, cx: &mut Context<Room>) {
    splash(room, true, None, cx);
}
fn splashed(cx: &mut App) { kept(cx).prefs.set("splashed", true); }
#[allow(dead_code)]
pub(super) fn kept_welcomed(cx: &mut App) -> bool { kept(cx).prefs.on("welcomed", false) }

/// Prepares the freshly-opened main app window and mounts the blurred in-app onboarding modal
/// silently behind the opaque window-sized splash, returning the exact screen-space target rect
/// of the modal card for the splash silk morph contraction.
pub(super) fn prepare_onboarding(
    room: &mut Room,
    screen: crate::float::Screen,
    silk_time: f32,
    window: &mut Window,
    cx: &mut Context<Room>,
) -> Option<splash_silk::CardTarget> {
    // If replaying from Settings, step back to the chat silently behind the opaque silk so the
    // blurred app workspace shows cleanly behind the onboarding card.
    if room.side == Some(crate::room::Side::Settings) {
        room.leave_settings(window, cx);
    }
    let rect = crate::stage::open_for_onboarding(room, screen, true, window, cx)?;
    let (body, me) = (room.body.clone(), cx.weak_entity());
    if room.parts.scenery.onboarding.is_none() {
        let view = cx.new(|cx| onboarding::Onboarding::new(body, me, &room.parts.clients, true, silk_time, window, cx));
        room.parts.scenery.onboarding = Some(view);
    }
    cx.notify();
    let u = screen.unit.max(1.0);
    // The splash shares the room frame. The destination is local to that window.
    let (rw, rh) = (rect.w / u, rect.h / u);
    let (cw, ch) = onboarding::card_size(rw, rh);
    Some(splash_silk::CardTarget {
        center: (0.5, 0.5),
        half: (cw * 0.5 / rw.max(1.0), ch * 0.5 / rh.max(1.0)),
        radius_pt: crate::dressing::eased(onboarding::CARD_RADIUS),
        fade_y: onboarding::hero_fade_ratio(ch),
    })
}

/// Wakes the in-app onboarding modal content and focuses the main window as the splash silk lands.
pub(super) fn handoff_onboarding(room: &mut Room, silk_time: f32, window: &mut Window, cx: &mut Context<Room>) {
    if let Some(view) = room.parts.scenery.onboarding.clone() {
        view.update(cx, |onb, cx| onb.handoff(silk_time, window, cx));
    }
    crate::stage::focus_onboarding(room, cx);
}

/// Shows the in-app onboarding modal over the blurred main window (also reachable from Settings → General).
pub fn welcome(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) {
    if room.parts.scenery.onboarding.is_some() {
        crate::stage::focus_onboarding(room, cx);
        return;
    }
    if room.parts.stage.shape != crate::stage::Shape::Room {
        let screen = crate::float::screens().into_iter().next().unwrap_or(crate::float::Screen::new(
            crate::float::Rect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 },
            crate::float::Rect { x: 0.0, y: 28.0, w: 1440.0, h: 800.0 },
            1.0,
        ));
        crate::stage::open_for_onboarding(room, screen, false, window, cx);
    }
    crate::float::veil(room, true, cx);
    let (body, me) = (room.body.clone(), cx.weak_entity());
    let view = cx.new(|cx| onboarding::Onboarding::new(body, me, &room.parts.clients, false, 2.2, window, cx));
    room.parts.scenery.onboarding = Some(view);
    cx.notify();
}
fn welcomed(cx: &mut App) {
    let prefs = &kept(cx).prefs;
    prefs.set("welcomed", true);
    if prefs.get::<usize>("welcomeStep").is_some() { prefs.forget("welcomeStep"); }
}

/// What goes behind everything of the window. Its corners carry letters only behind a chat with something said in it: a new one
/// has its landscape, and the other pages have enough of their own.
pub fn behind(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let chat = room.parts.stage.view() == crate::stage::View::Chat && !room.parts.sides.hides_room();
    let told = chat && (room.live() || room.front().is_some_and(|c| !c.items.is_empty()));
    // Held inside another: whoever keeps a state hears all of its news, and this one has some twenty four times a second. Told to the
    // window, they would lay out every column again for a background that only moves behind them.
    // And it is the same one wherever it is drawn, so that changing the design or opening the settings does not print it again.
    let view = match &room.parts.scenery.backdrop { Some(view) => view.clone(), None => { let view = cx.new(|cx| backdrop::Backdrop::new(window, cx)); room.parts.scenery.backdrop = Some(view.clone()); view } };
    // It is drawn right after this, so nobody has to be told.
    view.update(cx, |b, cx| {
        b.told = told;
        let reading = if chat && !told { 0.0 } else { 1.0 };
        if cx.reduce_motion() || kept(cx).choice.backdrop.place().is_none() { b.reading.jump(reading); }
        else { b.reading.ease(reading, 0.28, crate::feel::ease_in_out); }
    });
    div().absolute().inset_0().child(view).into_any_element()
}
/// Every backdrop there is: the big window and whatever cards are open.
#[cfg(feature = "puppet")]
fn backdrops(cx: &mut App) -> Vec<Entity<backdrop::Backdrop>> {
    if kept(cx).views.iter().any(|v| v.upgrade().is_none()) { change(cx).views.retain(|v| v.upgrade().is_some()); }
    kept(cx).views.iter().filter_map(|v| v.upgrade()).collect()
}
/// Which of the two conversations in sight a light is of: the one of the chat or the one of its margin.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot { Chat, Aside }
/// The light of the messages, for the column of a conversation: under its words.
pub fn beam(spot: Spot, cx: &mut App) -> AnyElement {
    let view = match &kept(cx).beams[spot as usize] { Some(b) => b.clone(), None => { let b = cx.new(|_| backdrop::Beam::of(spot == Spot::Aside)); change(cx).beams[spot as usize] = Some(b.clone()); b } };
    div().absolute().inset_0().child(view).into_any_element()
}
/// The same light as it goes over the words of a chat: put over them, it bends them as it passes.
pub fn wave(spot: Spot) -> impl IntoElement { crate::frost::swell(move |cx| kept(cx).beams[spot as usize].clone().and_then(|b| b.read(cx).wave())) }
/// A message left or an answer is ready: a light goes over its conversation, up or down.
pub fn glow(spot: Spot, light: backdrop::Light, cx: &mut App) { if let Some(b) = kept(cx).beams[spot as usize].clone() { b.update(cx, |b, cx| b.glow(light, cx)); } }

/// How long the light of an answer takes to go over the row of its conversation.
const PASSING: f32 = 1.5;
/// The row of a conversation that was answered while another was in sight: the light fills it from its left and leaves by its right,
/// once, the first time the row is drawn.
pub fn passing(room: &mut Room, id: &str, place: &str, radius: f32, cx: &mut App) -> Option<AnyElement> {
    let (turn, from) = room.parts.scenery.answered.get_mut(id)?;
    let turn = *turn;
    if from.get_or_insert_with(Instant::now).elapsed().as_secs_f32() >= PASSING || cx.reduce_motion() { room.parts.scenery.answered.remove(id); return None; }
    let k = kept(cx);
    let ink = place::hsla(backdrop::answered(k.choice.backdrop.light(k.dark)));
    let strong = if k.dark { 0.34 } else { 0.30 };
    Some(div().absolute().inset_0().rounded(px(radius)).with_animation(SharedString::from(format!("answered {place} {id} {turn}")), Animation::new(Duration::from_secs_f32(PASSING)), move |d, t| {
        let (front, tail) = pass(t);
        // A gradient has two ends: while it comes in what is behind the front is full, and then what is behind the tail is empty.
        let (left, right, at) = if tail <= 0.0 { (strong, 0.0, front) } else { (0.0, strong, tail) };
        d.bg(linear_gradient(90.0, linear_color_stop(ink.opacity(left), at - EDGE), linear_color_stop(ink.opacity(right), at)))
    }).into_any_element())
}
/// How soft its edge is, of the width of the row.
const EDGE: f32 = 0.6;
/// Where its front and its tail are, `t` of the way: the front is out before the tail comes in.
fn pass(t: f32) -> (f32, f32) {
    let far = 1.0 + EDGE;
    (crate::feel::ease_out((t / 0.5).min(1.0)) * far, crate::feel::ease_in_out(((t - 0.5) / 0.5).max(0.0)) * far)
}
/// Where the light of an answer goes: over its conversation if it is in sight, and else over the row of the conversation, or of the
/// one it is a margin of, which has none.
#[derive(Clone, PartialEq, Debug)]
enum Goes { Over(Spot), Row(String) }
fn goes(id: &str, of: Option<&str>, chat: Option<&str>, aside: Option<&str>) -> Goes {
    if chat == Some(id) { Goes::Over(Spot::Chat) } else if aside == Some(id) { Goes::Over(Spot::Aside) } else { Goes::Row(of.unwrap_or(id).to_owned()) }
}
/// What is in sight: the conversation of the page and the one of its margin.
fn sight(room: &Room) -> (Option<String>, Option<String>) {
    let s = &room.parts.stage;
    let covered = !s.roomy() && room.parts.aside.over;
    let chat = s.view() == crate::stage::View::Chat && !covered && !room.parts.sides.hides_room();
    (room.chat.clone().filter(|_| chat), crate::aside::shown(room))
}

fn statuses(room: &Room) -> Vec<(String, Status)> { room.desk.read(|s| s.statuses()) }
fn last_mine(room: &Room, chat: Option<&str>) -> Option<(String, f64)> {
    room.desk.read(|s| s.chat(chat?).and_then(|c| c.items.iter().rev().find(|i| i.mine).map(|i| (i.id.clone(), i.created))))
}

/// Something of the desk changed.
pub fn changed(room: &mut Room, _: &mut Window, cx: &mut Context<Room>) {
    let ready: Vec<String> = if room.desk.read(|s| s.unmoved(&room.parts.scenery.was)) { vec![] } else {
        let now = statuses(room);
        let was = std::mem::replace(&mut room.parts.scenery.was, now.clone());
        let worked: std::collections::HashSet<String> = was.into_iter().filter(|w| w.1 == Status::Working).map(|w| w.0).collect();
        now.into_iter().filter(|(id, status)| matches!(status, Status::Ready | Status::Idle) && worked.contains(id)).map(|(id, _)| id).collect()
    };
    let (chat, aside) = sight(room);
    // What is being looked at needs no sign in its row any more.
    if let Some(chat) = &chat { room.parts.scenery.answered.remove(chat); }
    let mut sent = [false; 2];
    for (spot, id) in [(Spot::Chat, room.chat.clone()), (Spot::Aside, aside.clone())] {
        let mine = last_mine(room, id.as_deref());
        let known = room.parts.scenery.mine[spot as usize].take();
        sent[spot as usize] = mine.as_ref().is_some_and(|(id, when)| known.as_ref() != Some(id) && room.parts.scenery.lit.as_ref() != Some(id) && bruh_core::model::now() - when < 3.0);
        let mine = mine.map(|m| m.0);
        if sent[spot as usize] { room.parts.scenery.lit = mine.clone(); }
        room.parts.scenery.mine[spot as usize] = mine;
        if sent[spot as usize] { glow(spot, backdrop::Light::Sent, cx); }
    }
    for id in ready { tell(room, &id, sent, cx); }
}
/// An answer is ready: it is told where it is, and not over a conversation that a message has just left, which has its own light.
fn tell(room: &mut Room, id: &str, sent: [bool; 2], cx: &mut Context<Room>) {
    let (chat, aside) = sight(room);
    let of = room.desk.read(|s| s.chat(id).and_then(|c| c.aside.as_ref()).map(|a| a.of.clone()));
    match goes(id, of.as_deref(), chat.as_deref(), aside.as_deref()) {
        Goes::Over(spot) => if !sent[spot as usize] { glow(spot, backdrop::Light::Ready, cx) },
        Goes::Row(row) => { let s = &mut room.parts.scenery; s.turn += 1; s.answered.insert(row, (s.turn, None)); cx.notify(); }
    }
}
/// What goes over the whole window, if anything.
pub fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    if let Some(view) = room.parts.scenery.onboarding.clone() {
        return Some(div().absolute().inset_0().child(view).into_any_element());
    }
    #[cfg(feature = "puppet")]
    if let Some(view) = room.parts.scenery.shown.clone() { return Some(div().absolute().inset_0().occlude().child(view).into_any_element()); }
    news::over(room, window, cx)
}
/// Reopens the cards, to go through all of them, the next time the large chat is visible.
pub fn reopen_news(room: &mut Room, cx: &mut Context<Room>) {
    room.parts.scenery.news.reopen();
    cx.notify();
}
/// Include new cards in Settings search as soon as they enter the gallery.
pub(crate) fn matches_card(group: &str, matches: &dyn Fn(&'static str) -> bool) -> bool {
    match group {
        "Paisajes" => place::PLACES.into_iter().any(|p| !p.gradient() && matches(p.name())),
        "Gradientes" => place::PLACES.into_iter().any(|p| p.gradient() && matches(p.name())),
        "Temas" => matches(mark!("Natural")) || place::PALETTES.iter().any(|p| matches(p.title)) || place::THEMES.iter().any(|t| matches(t.title)),
        "Arte ASCII" => crate::landscape::THEMES.into_iter().any(|l| matches(l.theme().title())),
        _ => false,
    }
}

/// Its page in Ajustes (the Swift app calls it «Fondo»).
pub use looks::accent as control;
pub use backdrop::field_at;
pub fn settings(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let (view, found) = (looks(room, window, cx), room.parts.sides.nav.lit);
    view.update(cx, |v, cx| v.find(found, cx));
    view.into_any_element()
}
/// What stays over the page of the backgrounds as it scrolls.
pub fn above(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    let looks = looks(room, window, cx);
    room.parts.scenery.above.get_or_insert_with(|| cx.new(|cx| looks::Above::new(looks, cx))).clone().into_any_element()
}
/// The settings were closed. The pictures of the backgrounds weigh tens of megabytes and are only seen there: after a while they go,
/// and not at once, because who tries backgrounds comes and goes.
pub fn left(cx: &mut Context<Room>) {
    cx.spawn(async move |room, cx| {
        cx.background_executor().timer(std::time::Duration::from_secs(if cfg!(feature = "puppet") { 6 } else { 60 })).await;
        let _ = room.update(cx, |room, cx| {
            let part = &mut room.parts.scenery;
            // The welcome shows them too.
            if room.side == Some(crate::room::Side::Settings) || part.onboarding.is_some() { return; }
            part.above = None;
            if let Some(looks) = part.looks.take() { for image in looks.update(cx, |l, _| l.pictures()) { cx.drop_image(image, None); } }
            photo::let_go(cx);
        });
    }).detach();
}
fn looks(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Entity<looks::Looks> {
    if let Some(view) = &room.parts.scenery.looks { return view.clone(); }
    let body = room.body.clone();
    let scroll = room.parts.sides.nav.scroll.clone();
    let view = cx.new(|cx| looks::Looks::new(body, scroll, window, cx));
    cx.subscribe(&view, |_, _, _: &looks::Ready, cx| cx.notify()).detach();
    room.parts.scenery.looks = Some(view.clone());
    view
}
/// For General: the themes, and the name and a small one of what is behind the chat.
pub fn general(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> (Div, String, Div) {
    let scale = window.scale_factor().min(2.0);
    let (small, (name, swatch)) = looks(room, window, cx).update(cx, |l, cx| {
        // Whoever is here is one click away from choosing a background: its page finds them printed.
        l.cards_of(cx.global::<Kept>().dark, scale);
        let small = [false, true].map(|dark| l.small(dark, scale, cx));
        let here = small[cx.global::<Kept>().dark as usize].clone();
        (small, looks::swatch(here, l, scale, window, cx))
    });
    (looks::theme_cards(room.body.clone(), small, cx), name, swatch)
}

/// An order of the script that looks at the window. `true` when it was for this part.
#[cfg(feature = "puppet")]
pub fn order(room: &mut Room, what: &str, rest: &str, window: &mut Window, cx: &mut Context<Room>) -> bool {
    let number = || rest.parse::<f32>().unwrap_or(0.0);
    let each = |cx: &mut Context<Room>, run: &dyn Fn(&mut backdrop::Backdrop, &mut Context<backdrop::Backdrop>)| for b in backdrops(cx) { b.update(cx, |b, cx| run(b, cx)); };
    match what {
        "fondo" => choose(false, window, cx, |c| c.backdrop = Backdrop::from_key(rest)),
        "presencia" => choose(false, window, cx, |c| c.presence = number()),
        "movimiento" => choose(false, window, cx, |c| c.motion = rest != "no"),
        #[cfg(target_os = "macos")]
        "escritorio" => looks::desktop::pretend(rest),
        "desenfoque" => choose(false, window, cx, |c| match rest.parse() {
            Ok(percent) => c.set_blur(percent),
            Err(_) => c.blur = rest != "no",
        }),
        "grano" => choose(false, window, cx, |c| c.grain = rest.parse().unwrap_or(c.grain)),
        "letras" => choose(false, window, cx, |c| c.letters = rest != "no"),
        "paisaje_chat" => choose(false, window, cx, |c| c.landscape_in_chat = rest != "no"),
        "material" => choose(false, window, cx, |c| c.solid = rest == "solid"),
        "esquema" => choose(false, window, cx, |c| c.scheme = Scheme::ALL.into_iter().find(|s| s.key() == rest).unwrap_or_default()),
        "vivo" => each(cx, &|b, _| b.forced = rest != "no"),
        // With the screen locked or the window covered nothing is drawn by itself: draws what changed, to measure what it costs.
        "bombear" => { beat::SEEN.store(true, std::sync::atomic::Ordering::Relaxed); window.spawn(cx, async move |cx| loop {
            cx.background_executor().timer(std::time::Duration::from_millis(1000 / 60)).await;
            cx.update(|_, cx| for w in cx.windows() { let _ = w.update(cx, |_, window, cx| window.draw(cx).clear(cx)); }).ok();
        }).detach(); }
        // Holds the opening of the next background at this point, or lets it go.
        "apertura" => each(cx, &|b, cx| { b.held = rest.parse().ok(); cx.notify(); }),
        "ola" => { *backdrop::HELD.lock().unwrap() = Some(number()); cx.refresh_windows(); }
        "brillo" => glow(Spot::Chat, if number() < 1.0 { backdrop::Light::Ready } else { backdrop::Light::Sent }, cx),
        "termina" => { let id = room.desk.read(|s| s.chats.iter().filter(|c| !c.items.is_empty()).nth(number() as usize).map(|c| c.id.clone())); if let Some(id) = id { tell(room, &id, [false; 2], cx); } }
        "sale" => glow(Spot::Aside, backdrop::Light::Sent, cx),
        "puntero" => {
            let (x, y) = rest.split_once(' ').unwrap_or(("0", "0"));
            let at = point(px(x.parse().unwrap_or(0.0)), px(y.parse().unwrap_or(0.0)));
            each(cx, &|b, cx| b.point_at(Some(at), cx));
        }
        "bienvenida" => welcome(room, window, cx),
        "paso" | "transicion" | "quieto" | "roce" | "vivo_bienvenida" => { if let Some(w) = room.parts.scenery.welcome { let _ = w.update(cx, |w, window, cx| w.order(what, rest, window, cx)); } }
        // Drawn from outside its view: a window cannot be drawn while what it shows is being changed.
        "bienvenida_foto" => { if let Some(w) = room.parts.scenery.welcome { let _ = AnyWindowHandle::from(w).update(cx, |_, window, cx| {
            window.refresh(); window.draw(cx).clear(cx);
            match window.render_to_image() { Ok(i) => { let _ = i.save(rest); eprintln!("foto {rest}"); } Err(e) => eprintln!("sin foto: {e}") }
        }); } }
        "splash" => {
            let size_override = rest.split_once('x').and_then(|(w, h)| Some((w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?)));
            splash(room, false, size_override, cx);
        }
        "onboarding" => welcome(room, window, cx),
        "onboarding_next" | "onboarding_try" | "onboarding_step" | "onboarding_down" | "onboarding_morph" | "onboarding_close" => {
            if let Some(view) = room.parts.scenery.onboarding.clone() {
                view.update(cx, |o, cx| o.order(what, rest, window, cx));
            }
        }
        "splash_t" | "splash_color" | "splash_roce" | "splash_salir" => {
            if let Some(w) = room.parts.scenery.splash {
                let _ = w.update(cx, |s, window, cx| s.order(what, rest, window, cx));
            }
        }
        "splash_foto" => {
            if let Some(w) = room.parts.scenery.splash {
                let _ = AnyWindowHandle::from(w).update(cx, |_, window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                    match window.render_to_image() {
                        Ok(i) => { let _ = i.save(rest); eprintln!("foto {rest}"); }
                        Err(e) => eprintln!("sin foto: {e}"),
                    }
                });
            }
        }
        "piezas" => room.parts.scenery.shown = (rest != "no").then(|| cx.new(|cx| looks::Pieces::new(window, cx)).into()),
        "deshacer" => { if let Some(view) = room.parts.scenery.shown.clone().and_then(|v| v.downcast::<looks::Pieces>().ok()) { view.update(cx, |p, cx| { p.held = rest.parse().ok(); cx.notify(); }); } }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{tone, place::*};
    use crate::look::Look;
    fn blank() -> Look { let c = gpui::white(); Look { paper: c, float: c, sheet: c, rail: c, card: c, lift: c, line: c, ink: gpui::black(), hue: gpui::black(), soft: c, faint: c, good: c, bad: c, wait: c, main: c, on_main: c } }
    /// The greys, the links and what is marked are read over every plain colour too.
    #[test]
    fn greys_can_be_read_over_every_colour() {
        for backdrop in super::place::colours().skip(1) { for dark in [true, false] {
            let mut l = Look::new(dark);
            tone(&mut l, backdrop, dark, true);
            let grounds = match backdrop { Backdrop::Palette(i) => PALETTES[i].ground(dark).to_vec(), _ => [vec![super::ground_of(backdrop, dark).unwrap()], backdrop.wash(dark).unwrap().to_vec()].concat() };
            let hex = |c: gpui::Hsla| { let c: gpui::Rgba = c.into(); [c.r, c.g, c.b].into_iter().fold(0u32, |all, v| all << 8 | (v * 255.0).round() as u32) };
            for ground in grounds.into_iter().chain([super::frame_of(backdrop, dark)[0]]) { for (name, grey, least) in [("soft", l.soft, 5.3), ("faint", l.faint, 4.4), ("hue", l.hue, 3.0)] {
                let seen = super::place::contrast(super::place::mix(ground, hex(grey.opacity(1.0 / grey.a)), grey.a as f64), ground);
                assert!(seen >= least, "{} {dark} {name}: {seen:.2}", backdrop.key());
            } }
        } }
    }
    /// The bar and the frame take the colour of the theme, apart from the page, and stay plain over what is drawn or a picture.
    #[test]
    fn the_frame_follows_every_theme_and_palette() {
        let plain = |dark| super::frame_of(Backdrop::Natural, dark);
        for dark in [true, false] {
            for backdrop in super::place::colours().skip(1) {
                let [frame, line] = super::frame_of(backdrop, dark);
                assert!(frame != plain(dark)[0] && frame != line && !backdrop.wash(dark).unwrap().contains(&frame), "{} {dark}", backdrop.key());
            }
            for backdrop in PLACES.into_iter().map(Backdrop::Place).chain([Backdrop::OWN]) { assert_eq!(super::frame_of(backdrop, dark), plain(dark)); }
        }
    }
    #[test]
    fn only_a_fresh_profile_gets_the_automatic_intro() {
        use super::automatic_intro;
        assert!(automatic_intro(false, false, false, false, false));
        for i in 0..5 {
            assert!(!automatic_intro(i == 0, i == 1, i == 2, i == 3, i == 4));
        }
    }
    #[test]
    fn scenes_and_gradients_keep_natural_surfaces() {
        let mut l = blank();
        tone(&mut l, Backdrop::Natural, true, false);
        assert!(l.rail.a < 0.05 && l.card == gpui::white());
        for dark in [true, false] {
            let surfaces = |b| {
                let mut l = Look::new(dark);
                tone(&mut l, b, dark, false);
                if b.place().is_some() { assert!(l.soft.a >= 0.9 && l.faint.a >= 0.8); }
                [l.rail, l.card, l.float, l.sheet, l.paper, l.lift, l.line]
            };
            for place in PLACES { assert_eq!(surfaces(Backdrop::Place(place)), surfaces(Backdrop::Natural)); }
        }
        // A picture leaves the panel as it was, and its greys stand out more.
        let mut l = blank();
        tone(&mut l, Backdrop::OWN, true, false);
        assert!(l.card == gpui::white() && l.soft.a > 0.8 && l.faint.a > 0.65);
    }
    /// Palettes and themes still tint the changes and simulator panels.
    #[test]
    fn the_sheet_follows_every_theme_and_palette_by_day_and_by_night() {
        let all = (0..THEMES.len()).map(Backdrop::Theme).chain((0..PALETTES.len()).map(Backdrop::Palette));
        for backdrop in all {
            let mut l = blank();
            tone(&mut l, backdrop, true, false);
            assert!(l.sheet == l.paper && l.sheet != l.float, "{}", backdrop.key());
            tone(&mut l, backdrop, false, false);
            assert!(l.sheet.l > 0.8 && l.sheet.l >= l.float.l, "{}", backdrop.key());
        }
        // With none, and with a picture whose colours are not known, it stays as it was.
        for backdrop in [Backdrop::Natural, Backdrop::OWN] { let mut l = blank(); l.sheet = gpui::black(); tone(&mut l, backdrop, true, false); assert!(l.sheet == gpui::black()); }
    }
    #[test]
    fn syntax_stays_readable_on_the_code_block_over_every_background() {
        use bruh_code::Tone::*;
        for p in PLACES.map(Backdrop::Place).into_iter().chain(super::place::colours()).chain([Backdrop::OWN]) { for dark in [true, false] {
            let mut l = Look::new(dark);
            tone(&mut l, p, dark, true);
            let ground = mix(super::nearest(p, dark), if dark { 0xECECEC } else { 0x1B1B1B }, crate::cards::code::TINT as f64);
            for token in [Comment, Str, Keyword, Number, Type, Call, Attribute, Added, Removed, Hunk] {
                let c = super::code_over(crate::cards::colour(token, dark, l), p, dark);
                let ratio = contrast(mix(ground, super::hex(c), c.a as f64), ground);
                assert!(ratio >= 4.5, "{} {dark} {token:?}: {ratio:.2}", p.key());
            }
        } }
    }
    #[test]
    fn code_is_read_over_a_theme_as_over_the_plain_sheet() {
        let indigo = hsla(0x5E5CE6);
        assert!(super::legible(indigo, hsla(0x1E1E1E), true) == indigo);
        for t in &THEMES {
            let ground = t.tones(true).ground;
            let c: gpui::Rgba = super::legible(indigo, hsla(ground), true).into();
            let hex = [c.r, c.g, c.b].into_iter().fold(0u32, |all, v| all << 8 | (v * 255.0).round() as u32);
            assert!(super::place::contrast(hex, ground) >= super::place::contrast(0x5E5CE6, 0x1E1E1E).min(4.5) - 0.05, "{}", t.key);
        }
    }
    #[test]
    fn what_floats_by_day_keeps_the_colour_of_the_background() {
        for i in 0..PALETTES.len() {
            for solid in [false, true] {
                let mut l = blank();
                tone(&mut l, Backdrop::Palette(i), false, solid);
                assert!(l.float.l < 0.965 && l.float.s > 0.0 && l.card == l.float, "{} {:?}", PALETTES[i].key, l.float);
            }
        }
    }
}

#[cfg(test)]
mod light {
    use super::{Goes, Spot, goes, pass};
    #[test]
    fn a_light_goes_over_its_conversation_and_no_other() {
        let to = |id, of| goes(id, of, Some("a"), Some("a·1"));
        assert_eq!((to("a", None), to("a·1", Some("a"))), (Goes::Over(Spot::Chat), Goes::Over(Spot::Aside)));
        // Another conversation, the margin of another and a margin that is not open are told in the bar.
        assert_eq!((to("b", None), to("b·1", Some("b")), to("a·2", Some("a"))), (Goes::Row("b".into()), Goes::Row("b".into()), Goes::Row("a".into())));
        assert_eq!(goes("a", None, None, None), Goes::Row("a".into()));
    }
    #[test]
    fn the_light_of_a_row_comes_and_goes_by_the_sides() {
        assert!(pass(0.0) == (0.0, 0.0) && pass(0.5).1 == 0.0 && pass(1.0) == (1.6, 1.6));
        assert!((0..100).all(|i| { let (a, b) = (pass(i as f32 / 100.0), pass((i + 1) as f32 / 100.0)); b.0 >= a.0 && b.1 >= a.1 && a.0 >= a.1 }));
    }
}
