//! What the user chooses of how the window looks beyond its colours: the letter it is written in and how round everything is. The
//! letters that come with Bruh are cut to the languages it speaks (Latin; Chinese is the one of the system in all of them).
use crate::{feel::tap, look::{Look, corner}, room::Room, room::settings::kit, typing::menu::{self, Entry}};
use bruh_system::chime::Chime;
use bruh_lang::t;
use gpui::{prelude::*, *};
use std::{borrow::Cow, sync::{RwLock, atomic::{AtomicU32, Ordering::Relaxed}}};

/// How wide the words of a chat may get, in points: the usual, wide and as wide as its page.
pub const CHAT: &str = "chatWidth";
pub const WIDTHS: [u32; 3] = [660, 820, 0];
static CHAT_WIDE: AtomicU32 = AtomicU32::new(WIDTHS[0]);
fn width(kept: f64) -> u32 { WIDTHS.into_iter().find(|w| *w as f64 == kept).unwrap_or(WIDTHS[0]) }
pub fn choose_chat(kept: f64) { CHAT_WIDE.store(width(kept), Relaxed); }
/// The widest the column of a chat gets in the big window. What has no limit still ends where its page does.
pub fn chat_wide() -> f32 { match CHAT_WIDE.load(Relaxed) { 0 => 4000.0, w => w as f32 } }
/// The air at each side of that column: as wide as the page, it leaves their place to what stands at its edges.
pub fn chat_air(roomy: bool) -> f32 { if roomy && CHAT_WIDE.load(Relaxed) == 0 { 34.0 } else { 14.0 } }
pub const LETTER: &str = "letter";
pub const CORNERS: &str = "corners";
const SYSTEM: &str = ".SystemUIFont";
/// Those of the system have a name of their own in each one, so what is kept is a key and not the name.
const ROUND: &str = "round";
const SERIF: &str = "serif";
/// The ones that come with him.
const OWN: [&str; 4] = ["Inter", "Geist", "Instrument Sans", "Figtree"];
/// In percent of the usual: square, discreet, usual, generous and very round.
pub const STEPS: [u32; 5] = [0, 50, 100, 145, 200];

static NOW: RwLock<String> = RwLock::new(String::new());

macro_rules! files { ($($name:literal),*) => { [$(include_bytes!(concat!("../assets/fonts/", $name, ".ttf")) as &'static [u8]),*] }; }
/// Before anything is written with them.
pub fn load(cx: &App) {
    let all = files!["Inter-Regular", "Inter-Medium", "Inter-SemiBold", "Inter-Bold", "Geist-Regular", "Geist-Medium", "Geist-SemiBold", "Geist-Bold", "InstrumentSans-Regular", "InstrumentSans-Medium", "InstrumentSans-SemiBold", "InstrumentSans-Bold", "Figtree-Regular", "Figtree-Medium", "Figtree-SemiBold", "Figtree-Bold"];
    if let Err(e) = cx.text_system().add_fonts(all.into_iter().map(Cow::Borrowed).collect()) { eprintln!("letters: {e}"); }
}
/// The name the system knows it by.
fn family(key: &str) -> SharedString {
    match key {
        "" => SYSTEM.into(),
        ROUND => if cfg!(target_os = "macos") { ".AppleSystemUIFontRounded" } else { "Segoe UI Variable Text" }.into(),
        SERIF => if cfg!(target_os = "macos") { ".AppleSystemUIFontSerif" } else { "Georgia" }.into(),
        name => name.to_owned().into(),
    }
}
pub fn letter() -> SharedString { family(&NOW.read().unwrap()) }
/// One that is no longer installed would be drawn as another anyway: it goes back to the one of the system, and says so.
pub fn choose_letter(key: &str, cx: &App) {
    let there = matches!(key, "" | ROUND | SERIF) || OWN.contains(&key) || cx.text_system().all_font_names().iter().any(|n| n == key);
    *NOW.write().unwrap() = if there { key.into() } else { String::new() };
}
/// The nearest to what was kept, so a file written by hand never leaves something that is not in the row.
fn step(kept: f64) -> u32 { STEPS.into_iter().min_by(|a, b| (*a as f64 - kept).abs().total_cmp(&(*b as f64 - kept).abs())).unwrap_or(100) }
pub fn choose_corners(kept: f64) {
    let part = step(kept);
    corner::choose(part);
    #[cfg(target_os = "macos")]
    gpui_platform_macos::corners::choose(part);
    #[cfg(windows)]
    gpui_platform_windows::corners::choose(part);
}

/// The radius on the screen of the field and of what docks to it. It shrinks as everything does, but grows by a third of it: the
/// round button at its end keeps its middle where it is, and with a corner that doubled the curve would graze it.
pub use corner::{eased, undone};
/// The radius to give to a box that goes with the field.
pub fn field(usual: f32) -> f32 { undone(eased(usual)) }

/// The corner as the graphics card draws it in a box (`soften`, in the shaders), for what is drawn as a line and has to fall on it:
/// how far from the end it begins to turn, and the exponent of its curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn { pub reach: f32, pub power: f32 }
impl Turn {
    /// `room` is half the short side of the box.
    pub fn of(radius: f32, room: f32) -> Turn {
        if radius <= 0.0 || room <= 0.0 { return Turn { reach: 0.0, power: 2.0 }; }
        if radius >= room - 0.25 { return Turn { reach: radius.min(room), power: 2.0 }; }
        let reach = (radius * 1.528665).min(room);
        Turn { reach, power: -1.0 / (1.0 - 0.292893 * radius / reach).log2() }
    }
    /// The same corner, `by` further in.
    pub fn inside(self, by: f32) -> Turn { Turn { reach: (self.reach - by).max(0.0), ..self } }
    /// How far its edge has gone down, that far from its side.
    #[cfg(test)]
    pub fn drop(self, along: f32) -> f32 {
        if along >= self.reach { return 0.0; }
        self.reach * (1.0 - (1.0 - (1.0 - along.max(0.0) / self.reach).powf(self.power)).max(0.0).powf(1.0 / self.power))
    }
    /// From its side to its top, measured from the corner of the box.
    pub fn points(self) -> impl DoubleEndedIterator<Item = (f32, f32)> {
        const MANY: usize = 16;
        (0..=MANY).map(move |i| {
            let (sin, cos) = (i as f32 / MANY as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
            let out = |v: f32| self.reach * (1.0 - v.max(0.0).powf(2.0 / self.power));
            (out(cos), out(sin))
        })
    }
}

fn name(key: &str) -> SharedString { match key { "" => t!("Del sistema").into(), ROUND => t!("Redondeada").into(), SERIF => t!("Con serifa").into(), own => own.to_owned().into() } }
/// The menu of letters: each one with a sample of itself.
pub fn letters(cx: &mut Context<Room>) -> AnyElement {
    let me = cx.entity().downgrade();
    let now = NOW.read().unwrap().clone();
    let words = name(&now);
    menu::trigger("letter", true, move |_, cx| {
        let row = |key: String| {
            let (me, on, sample, title) = (me.clone(), key == now, family(&key), name(&key));
            Entry::row(title, move |window, cx| {
                let _ = me.update(cx, |room, _| { room.body.prefs.set(LETTER, &key); room.body.chimes.play(Chime::Pick); });
                choose_letter(&key, cx);
                crate::look::dress(Some(window), cx);
                cx.refresh_windows();
            }).picture(move |_, cx| div().font_family(sample.clone()).text_size(px(14.0)).text_color(Look::of(cx).ink).child("Aa").into_any_element()).on(on)
        };
        let mut all: Vec<Entry> = ["", ROUND, SERIF].into_iter().filter(|k| cfg!(target_os = "macos") || *k != ROUND).chain(OWN).map(|k| row(k.to_owned())).collect();
        let mut others = cx.text_system().all_font_names();
        others.retain(|n| !n.starts_with(['.', '@']) && !OWN.contains(&n.as_str()));
        others.sort_by_key(|n| n.to_lowercase());
        others.dedup();
        all.push(Entry::line());
        all.push(Entry::more(t!("Instaladas"), others.into_iter().map(row).collect()).icon("type"));
        all
    }, kit::chosen("letter", words, cx)).mr(px(-8.0)).into_any_element()
}
/// The three widths of the chat.
pub fn widths(cx: &mut Context<Room>) -> AnyElement {
    let (now, me) = (CHAT_WIDE.load(Relaxed), cx.entity().downgrade());
    let names = [("chat-usual", t!("Normal")), ("chat-wide", t!("Amplio")), ("chat-whole", t!("Completo"))];
    bruh_ui::components::Choices::new(names.into_iter().zip(WIDTHS).map(|((id, name), w)| (id.into(), name.into(), w == now)).collect())
        .on_change(move |n, _, cx| {
            let w = WIDTHS[*n];
            let _ = me.update(cx, |room, _| { room.body.chimes.play(Chime::Pick); room.body.prefs.set(CHAT, w); });
            choose_chat(w as f64);
            cx.refresh_windows();
        }).into_any_element()
}
/// Five corners in a row, from the square one to the roundest, each drawn as it leaves things.
pub fn corners(cx: &mut Context<Room>) -> AnyElement {
    let l = Look::of(cx);
    let now = corner::part();
    let names = [t!("Rectas"), t!("Discretas"), t!("Normales"), t!("Amplias"), t!("Muy redondas")];
    div().flex().items_center().gap(px(2.0)).p(px(2.0)).rounded(crate::look::corner::ROW).bg(l.ink.opacity(0.055)).children(STEPS.into_iter().zip(names).enumerate().map(|(i, (part, said))| {
        let on = part == now;
        crate::speech::tip(said, said).child(tap(("corner", i), move |p, _, _| {
            let ink = if on { l.ink } else { crate::feel::tint(l.soft, l.ink, p.light) };
            div().size_full().flex().items_center().justify_center().rounded(px(6.0)).bg(l.ink.opacity(if on { 0.11 } else { 0.05 * p.light }))
                .child(canvas(|_, _, _| {}, move |b, _, window, _| {
                    // Drawn as a line and not as a box: the box would take the corners that are chosen.
                    let r = b.size.width * (i as f32 * 0.25).min(0.96);
                    let mut path = PathBuilder::stroke(px(1.6));
                    path.move_to(b.bottom_left());
                    path.line_to(point(b.left(), b.top() + r));
                    path.curve_to(point(b.left() + r, b.top()), b.origin);
                    path.line_to(b.top_right());
                    if let Ok(path) = path.build() { window.paint_path(path, ink); }
                }).size(px(11.0 * p.scale)))
        }).w(px(34.0)).h(px(24.0)).aria_label(said).on_click(cx.listener(move |room, _, _, cx| {
            if corner::part() == part { return; }
            room.body.chimes.play(Chime::Pick);
            room.body.prefs.set(CORNERS, part);
            choose_corners(part as f64);
            cx.refresh_windows();
        })))
    })).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    // `gpui` brings a `test` of its own with the star, and it calls itself.
    #[core::prelude::v1::test]
    fn what_was_kept_is_always_in_the_row() {
        for s in STEPS { assert_eq!(step(s as f64), s); }
        assert_eq!((step(-4.0), step(110.0), step(900.0)), (0, 100, 200));
        for w in WIDTHS { assert_eq!(width(w as f64), w); }
        assert_eq!(width(5000.0), 660);
    }
    #[core::prelude::v1::test]
    fn the_send_button_keeps_its_air_in_every_corner() {
        // A button of 28, 8 in from both sides of a field of one line.
        for part in STEPS {
            let turn = Turn::of(corner::eased_to(22.0, part), 39.0);
            let near = turn.points().map(|(x, y)| (x - 22.0).hypot(y - 22.0) - 14.0).fold(f32::MAX, f32::min);
            assert!(near > 4.0, "{part}: {near}");
        }
        assert_eq!((corner::eased_to(22.0, 0), corner::eased_to(22.0, 50), corner::eased_to(22.0, 100)), (0.0, 11.0, 22.0));
    }
    #[core::prelude::v1::test]
    fn a_line_falls_on_the_corner_of_the_box() {
        for (radius, room) in [(22.0, 39.0), (29.0, 39.0), (11.0, 39.0), (16.0, 16.0)] {
            let turn = Turn::of(radius, room);
            for (x, y) in turn.points() { assert!((turn.drop(x) - y).abs() < 0.05, "{radius}: {x} {y} {}", turn.drop(x)); }
            // It goes by the middle of the circle of its radius.
            let half = radius * (1.0 - std::f32::consts::FRAC_1_SQRT_2);
            assert!((turn.drop(half) - half).abs() < 0.05);
        }
        assert_eq!(Turn::of(0.0, 39.0).drop(0.0), 0.0);
    }
}

// The crates of `vendor` are outside the workspace and nobody runs their tests: this one goes with ours.
#[cfg(test)]
#[path = "../../../vendor/corners.rs"]
#[allow(dead_code)]
mod parts_of_a_box;
