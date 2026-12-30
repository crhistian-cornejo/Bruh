//! «Crear»: what Bruh can make from nothing, each with its own colour and one letter. The colours are asked for here: they tell a
//! sheet from a document before the words are read. Everywhere else an icon is in the ink of the text.
use super::menu::{Entry, Picture};
use crate::{look::Look, room::Room, symbols::{self, Weight}};
use gpui::{prelude::*, *};
use std::rc::Rc;

/// Its icon in two tones. The hue is of the thing, and the light is of the appearance.
fn drawn(icon: &'static str, hue: f32) -> Picture {
    Rc::new(move |_, cx| {
        let dark = Look::of(cx).paper.l < 0.5;
        symbols::icon(icon).weight(Weight::Duotone).size(px(18.0)).text_color(hsla(hue / 360.0, if dark { 0.80 } else { 0.78 }, if dark { 0.66 } else { 0.47 }, 1.0)).into_any_element()
    })
}
fn made(title: &'static str, letter: &'static str, icon: &'static str, hue: f32, run: impl Fn(&mut Window, &mut App) + 'static) -> Entry { Entry { picture: Some(drawn(icon, hue)), ..Entry::row(title, run).letter(letter) } }
/// The words that ask for it, in the field and ready to go on writing.
fn ask(room: &mut Room, words: &'static str, window: &mut Window, cx: &mut Context<Room>) {
    // What he had already written is what it is about.
    let said = room.fields.text.read(cx).value().trim().to_string();
    room.fields.write(format!("{words} {said}"), window, cx);
    cx.notify();
}

pub fn menu(room: &WeakEntity<Room>) -> Entry {
    let does = |run: fn(&mut Room, &mut Window, &mut Context<Room>)| { let room = room.clone(); move |window: &mut Window, cx: &mut App| { let _ = room.update(cx, |room, cx| run(room, window, cx)); } };
    Entry::more(t!("Crear"), vec![
        made(t!("Documento"), "D", "file-text", 214.0, does(|room, window, cx| ask(room, t!("Crea un documento de Word sobre"), window, cx))),
        made(t!("Hoja de cálculo"), "H", "table", 146.0, does(|room, window, cx| ask(room, t!("Crea una hoja de Excel con"), window, cx))),
        made(t!("Presentación"), "P", "presentation", 28.0, does(|room, window, cx| ask(room, t!("Crea una presentación sobre"), window, cx))),
        made(t!("Gráfica"), "G", "chart-column", 268.0, does(|room, window, cx| ask(room, t!("Haz una gráfica de"), window, cx))),
        made(t!("Lienzo"), "L", "shapes", 334.0, does(|room, window, cx| crate::canvas::begin(room, window, cx))),
        Entry::line(),
        Entry { letter: "N", picture: Some(drawn("folder-plus", 42.0)), ..crate::newproject::blank_entry(room, t!("Proyecto")) },
        made(t!("Agente"), "A", "users", 186.0, does(|room, window, cx| room.create_agent(window, cx))),
        made(t!("Automatización"), "U", "calendar-clock", 238.0, does(crate::room::settings::automations::page::visit)),
    ]).icon("circle-plus")
}
