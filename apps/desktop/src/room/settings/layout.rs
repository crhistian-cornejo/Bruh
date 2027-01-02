//! Three groups of «General»: how the bar is laid out, what Return does and how code is read.
use super::{super::*, kit};
use crate::{coding, room::rail::split::{self, Way}, review::{self, list::{Columns, Ink}}, typing::{enter, menu::{self, Entry}}};

/// A menu of several that are on or off at the same time. What it says closed is how many are on.
fn several(id: &'static str, words: String, entries: impl Fn(&Room, WeakEntity<Room>) -> Vec<Entry> + 'static, cx: &mut Context<Room>) -> AnyElement {
    let me = cx.entity().downgrade();
    let all = move |_: &mut Window, cx: &mut App| me.upgrade().map(|room| entries(room.read(cx), me.clone())).unwrap_or_default();
    menu::trigger(id, true, all, kit::chosen(id, words.into(), cx)).mr(px(-8.0)).into_any_element()
}
impl Room {
    pub(super) fn bar_group(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let divided = self.bar_divided();
        let shape = kit::menu("bar-shape", split::DIVIDED, vec![("mixed".into(), t!("Agentes e hilos juntos").into()), ("split".into(), t!("Uno cada vez").into())], if divided { "split" } else { "mixed" }.into(), cx, |room, key, choice, cx| { room.body.prefs.set(key, choice == "split"); cx.notify(); });
        let pages = several("bar-pages", match self.ways().len() { 0 => t!("Ninguna").into(), n if n == Way::ALL.len() => t!("Todas").into(), n => tf!("{n} de {all}", n = n, all = Way::ALL.len()) },
            |room, me| { let on = room.ways(); Way::ALL.into_iter().map(|way| { let me = me.clone(); Entry::row(way.title(), move |_, cx| { let _ = me.update(cx, |room, cx| room.turn_way(way, cx)); }).icon(way.icon()).on(on.contains(&way)) }).collect() }, cx);
        let top = self.kept(split::PAGES, false, window, cx);
        let note = if divided { tf!("Arriba cambias entre agentes e hilos, o con {keys}.", keys = crate::hotkeys::label(crate::hotkeys::Act::Lane)) } else { String::new() };
        let mut rows = vec![kit::row(t!("Páginas de la barra"), "", None, Some(pages), self.lit("Páginas de la barra"), cx)];
        // The classic bar is laid out in one way.
        if crate::interface::new() {
            rows.insert(0, kit::row(t!("Disposición de la barra"), note, None, Some(shape), self.lit("Disposición de la barra"), cx));
            rows.push(kit::row(t!("Páginas arriba"), t!("En una lista con su nombre. Apagado, son iconos al pie."), None, Some(top), self.lit("Páginas arriba"), cx));
        }
        kit::group(t!("Barra lateral"), None, rows, "", cx).into_any_element()
    }
    pub(super) fn enter_group(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let rows = enter::rows(self, |room, name| room.lit(name), cx);
        kit::group(t!("Al escribir"), None, rows, "", cx).into_any_element()
    }
    pub(super) fn code_group(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let size = kit::menu("code-size", coding::SIZE, coding::SIZES.map(|n| (n.to_string().into(), tf!("{n} puntos", n = n).into())).to_vec(), coding::points().to_string().into(), cx, |room, key, choice, cx| {
            let Ok(points) = choice.parse::<u32>() else { return };
            room.body.prefs.set(key, points);
            coding::choose_size(points as f64);
            room.remeasure();
            cx.refresh_windows();
        });
        let now = Columns::named(&self.body.prefs.text("reviewColumns"));
        let view = kit::menu("code-view", "reviewColumns", [Columns::Auto, Columns::One, Columns::Two].map(|c| (c.key().into(), match c { Columns::Auto => t!("Según el ancho"), Columns::One => t!("Una columna"), Columns::Two => t!("Dos columnas") }.into())).to_vec(), now.key().into(), cx, |room, _, choice, cx| review::set_columns(room, Columns::named(choice), cx));
        let colours = kit::menu("code-colours", coding::COLOURS, vec![("red".into(), t!("Verde y rojo").into()), (coding::BLUE.into(), t!("Azul y naranja").into())], if coding::apart() { coding::BLUE } else { "red" }.into(), cx, |room, key, choice, cx| {
            room.body.prefs.set(key, choice);
            coding::choose_colours(choice);
            cx.refresh_windows();
        });
        let folded = coding::folded(self);
        let words = if folded.is_empty() { t!("Ninguno").to_owned() } else { folded.iter().map(|s| bruh_lang::tr(s.title())).collect::<Vec<_>>().join(", ") };
        let hidden = several("code-folded", words, |room, me| { let on = coding::folded(room); coding::Sort::ALL.into_iter().map(|sort| { let me = me.clone(); Entry::row(bruh_lang::tr(sort.title()), move |_, cx| { let _ = me.update(cx, |room, cx| { coding::turn(room, sort); cx.notify(); }); }).on(on.contains(&sort)) }).collect() }, cx);
        kit::group(t!("Código"), None, vec![
            sample(window, cx),
            kit::row(t!("Tamaño del código"), t!("En el chat, los archivos y los cambios."), None, Some(size), self.lit("Tamaño del código"), cx),
            kit::row(t!("Vista de los cambios"), "", None, Some(view), self.lit("Vista de los cambios"), cx),
            kit::row(t!("Colores de los cambios"), t!("Azul y naranja se distinguen mejor con daltonismo."), None, Some(colours), self.lit("Colores de los cambios"), cx),
            kit::row(t!("Plegar en las pull requests"), t!("Llegan cerrados y se abren con un clic."), None, Some(hidden), self.lit("Plegar en las pull requests"), cx),
        ], "", cx).into_any_element()
    }
}
/// A few lines changed, as they will be read.
fn sample(window: &Window, cx: &App) -> AnyElement {
    let ink = Ink::of(window, cx);
    let tall = review::list::line_tall() + 3.0;
    let line = |number: &'static str, words: &'static str, tint: Option<Hsla>| div().relative().w_full().h(px(tall)).flex().items_center().when_some(tint, |d, t| d.bg(t.opacity(0.11)).child(div().absolute().left_0().top_0().bottom_0().w(px(3.0)).bg(t.opacity(0.8))))
        .child(div().flex_none().w(px(44.0)).flex().justify_end().text_size(px(10.5)).text_color(tint.unwrap_or(ink.l.faint)).child(number))
        .child(div().flex_1().min_w_0().pl(px(12.0)).truncate().text_size(px(coding::points() as f32)).line_height(px(review::list::line_tall())).child(words));
    div().w_full().py(px(8.0)).flex().flex_col().font(ink.mono.clone())
        .child(line("1", "fn saluda(nombre: &str) -> String {", None))
        .child(line("2", "    format!(\"Hola\")", Some(ink.less)))
        .child(line("2", "    format!(\"Hola, {nombre}\")", Some(ink.more)))
        .child(line("3", "}", None)).into_any_element()
}
