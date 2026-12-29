//! What a right click on him or on his tab offers: the menus of Avatar.swift and SideTab.swift, drawn here as the system draws
//! them, with their own little window.
use super::{Touch, hub::*, native, person::run_later, place::*, settings::{NAMES, perch_icon, person_icon, swatch}};
use crate::look::{Look, glyph};
use bruh_figure::{Mood, Shape};
use gpui::{prelude::*, *};

pub struct Menu {
    pub shown: Option<Shown<MenuView>>, at: Rect, tab: bool,
    /// What flies out, when something does: 0 how he looks and where he is; and whether it goes to the left.
    pub open: Option<u8>, flipped: bool,
    /// The buttons were let go since it opened, so the next press counts.
    armed: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Item { Talk, Review, Chat, Settings, Agents, Music, Hide, Looks, Show, Usage, Line, Quit }

const WIDE: f32 = 214.0;
const ROW: f32 = 26.0;
const LINE: f32 = 9.0;
const PAD: f32 = 5.0;
/// The panel of how he looks: its width and height, and the side of each picture, colour and control in it.
const LOOKS: (f32, f32) = (238.0, 224.0);
const CELL: (f32, f32, f32) = (37.0, 31.0, 28.0);
/// Room around for its shadow.
const EDGE: f32 = 14.0;

/// To talk with him, what he keeps, how he looks and the app, in this order. The ones that open something another part keeps only show
/// when it listens.
fn items(tab: bool, claimed: bool) -> Vec<Item> {
    let mut all = if tab { vec![Item::Show, Item::Usage, Item::Line, Item::Quit] } else {
        vec![Item::Talk, Item::Chat, Item::Review, Item::Line, Item::Agents, Item::Music, Item::Line, Item::Looks, Item::Line, Item::Settings, Item::Hide, Item::Quit]
    };
    if !claimed { all.retain(|i| !matches!(i, Item::Review | Item::Agents | Item::Usage)); }
    all
}
fn tall(all: &[Item]) -> f32 { PAD * 2.0 + all.iter().map(|i| if matches!(i, Item::Line) { LINE } else { ROW }).sum::<f32>() }
/// How far down the panel an item starts.
fn row_top(all: &[Item], item: Item) -> f32 { tall(&all[..all.iter().position(|i| *i == item).unwrap_or(0)]) - PAD }
/// Where the flyout goes, from the top of the main panel: by its row, and never lower than the menu when it can.
fn fly_top(all: &[Item]) -> f32 { (row_top(all, Item::Looks) - PAD).min(tall(all) - LOOKS.1).max(0.0) }

impl Hub {
    pub fn open_menu(&mut self, tab: bool, cx: &mut Context<Self>) {
        self.close_menu(cx);
        if !tab { self.want_thumbs(cx); }
        self.drag = None;
        self.bubble_hush(cx);
        let corner = native::pointer();
        let screen = self.screen_of(corner);
        let (u, area) = (screen.unit, screen.usable);
        let all = items(tab, self.claimed);
        let main = tall(&all);
        let full = if tab { main } else { main.max(fly_top(&all) + LOOKS.1) };
        // Below and to the right of the click, or the other way when it does not fit.
        let x = if corner.0 + WIDE * u <= area.right() { corner.0 } else { corner.0 - WIDE * u };
        let y = if corner.1 + full * u <= area.bottom() { corner.1 } else { (area.bottom() - full * u).max(area.y) };
        let flipped = x + (WIDE + LOOKS.0) * u > area.right();
        let extra = if tab { 0.0 } else { LOOKS.0 };
        let at = Rect { x: (x - (EDGE + if flipped { extra } else { 0.0 }) * u).round(), y: (y - EDGE * u).round(), w: ((WIDE + extra + EDGE * 2.0) * u).round(), h: ((full + EDGE * 2.0) * u).round() };
        self.menu = Some(Menu { shown: None, at, tab, open: None, flipped, armed: false });
        self.open(MENU, at, (at.w / u, at.h / u), 2, |hub, _, cx| cx.new(|cx| { let watch = cx.observe(&hub, |_, _, cx| cx.notify()); MenuView { hub, _watch: watch } }), |h, shown, _| {
            if let Some(menu) = &mut h.menu { run_later(vec![Op::Place(shown.native, menu.at)]); menu.shown = Some(shown); }
        }, cx);
        self.tick_soon(cx);
    }
    pub fn close_menu(&mut self, cx: &mut Context<Self>) { self.rounds[MENU] += 1; if let Some(w) = self.menu.take().and_then(|m| m.shown) { shut(w.window, cx); cx.notify(); } }
    pub fn unfold(&mut self, which: Option<u8>, cx: &mut Context<Self>) { if let Some(menu) = &mut self.menu { if menu.open != which { menu.open = which; cx.notify(); } } }
    /// Closes it on a press anywhere else, and lets the clicks around its panels through.
    pub fn tick_menu(&mut self, pointer: (f32, f32), buttons: (bool, bool), cx: &mut Context<Self>) -> bool {
        let u = self.menu.as_ref().map(|m| self.screen_of(m.at.mid()).unit).unwrap_or(1.0);
        let claimed = self.claimed;
        let Some(menu) = &mut self.menu else { return false };
        let pressed = buttons.0 || buttons.1;
        if !pressed { menu.armed = true; }
        let all = items(menu.tab, claimed);
        let p = ((pointer.0 - menu.at.x) / u - EDGE, (pointer.1 - menu.at.y) / u - EDGE);
        let main_x = if menu.flipped && !menu.tab { LOOKS.0 } else { 0.0 };
        let mut inside = Rect { x: main_x, y: 0.0, w: WIDE, h: tall(&all) }.has(p);
        if menu.open.is_some() { inside |= Rect { x: if menu.flipped { 0.0 } else { WIDE }, y: fly_top(&all), w: LOOKS.0, h: LOOKS.1 }.has(p); }
        if let Some(shown) = &mut menu.shown { shown.pass(!inside, &mut self.ops); }
        if pressed && menu.armed && !inside { self.close_menu(cx); }
        true
    }
    fn pick(&mut self, item: Item, cx: &mut Context<Self>) {
        match item {
            Item::Looks => return self.unfold(Some(0), cx),
            _ => self.close_menu(cx),
        }
        match item {
            Item::Talk => self.ask(cx, |room, window, cx| room.talk_aloud(window, cx)),
            Item::Chat => self.open_chat(None, cx),
            Item::Review => cx.emit(Touch::Review),
            Item::Agents => cx.emit(Touch::Agents),
            Item::Usage => cx.emit(Touch::Usage),
            Item::Settings | Item::Music => {
                let music = item == Item::Music;
                self.ask(cx, move |room, window, cx| if music { crate::stage::open(room, crate::stage::Page::Music, window, cx) } else { room.configure(None, window, cx) });
            }
            Item::Hide => self.put_away(cx),
            Item::Show => self.reveal(cx),
            Item::Quit => cx.defer(|cx| cx.quit()),
            Item::Line | Item::Looks => {}
        }
        self.flush(cx);
        self.tick_soon(cx);
        cx.notify();
    }
}

/// Something chosen in the panel of how he looks: it is seen on him at once, and the menu stays to try another.
fn choose(hub: &Entity<Hub>, make: impl Fn(&mut Hub, &mut Context<Hub>) + 'static) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let hub = hub.clone();
    move |_, _, cx| hub.update(cx, |h, cx| { make(h, cx); h.body.chimes.play(bruh_system::chime::Chime::Pick); h.save(); h.flush(cx); h.tick_soon(cx); cx.notify(); })
}

pub struct MenuView { hub: Entity<Hub>, _watch: Subscription }
impl MenuView {
    fn ground(wide: f32, cx: &App) -> Div {
        let l = Look::of(cx);
        div().absolute().w(px(wide)).rounded(px(13.0)).bg(l.card).border_1().border_color(l.line).shadow(vec![crate::look::shadow(0.24, 16.0, 5.0)])
    }
    fn panel(&self, all: Vec<Item>, cx: &mut Context<Self>) -> Div {
        let l = Look::of(cx);
        let h = self.hub.read(cx);
        let Some(menu) = &h.menu else { return div() };
        let (talking, open) = (h.body.calling(), menu.open);
        let rows: Vec<AnyElement> = all.into_iter().enumerate().map(|(n, item)| {
            let (mark, words) = match item {
                Item::Line => return div().h(px(LINE)).px(px(13.0)).flex().items_center().child(div().w_full().h(px(1.0)).bg(l.ink.opacity(0.10))).into_any_element(),
                Item::Talk if talking => ("audio-lines", t!("Terminar la charla")),
                Item::Talk => ("audio-lines", t!("Hablar en vivo")),
                Item::Chat => ("message-circle", t!("Conversación")),
                Item::Review => ("app-window", t!("Revisar la ventana")),
                Item::Agents => ("users", t!("Agentes")),
                Item::Music => ("music", t!("Música")),
                Item::Looks => ("palette", t!("Personalizar")),
                Item::Settings => ("settings", t!("Ajustes")),
                Item::Hide => ("minimize-2", t!("Esconder")),
                Item::Show => ("eye", t!("Mostrar a Bruh")),
                Item::Usage => ("gauge", t!("Uso de los modelos")),
                Item::Quit => ("power", t!("Salir de Bruh")),
            };
            let parent = (item == Item::Looks).then_some(0u8);
            let (hub, over) = (self.hub.clone(), self.hub.clone());
            div().id(("row", n)).h(px(ROW)).mx(px(PAD)).px(px(8.0)).flex().items_center().gap(px(9.0)).rounded(px(8.0))
                .when(parent.is_some() && parent == open, |d| d.bg(l.ink.opacity(0.1))).hover(|d| d.bg(l.ink.opacity(0.1))).active(|d| d.bg(l.ink.opacity(0.16)))
                .child(div().size(px(16.0)).flex_none().flex().items_center().justify_center().child(glyph(mark, 16.0, l.ink)))
                .child(div().flex_1().whitespace_nowrap().child(words))
                .when(parent.is_some(), |d| d.child(glyph("chevron-right", 12.0, l.soft)))
                // A parent opens its flyout under the pointer, and any other row closes it.
                .on_hover(move |on: &bool, _, cx| if *on { over.update(cx, |h, cx| h.unfold(parent, cx)) })
                .on_click(move |_, _, cx| hub.update(cx, |h, cx| h.pick(item, cx)))
                .into_any_element()
        }).collect();
        Self::ground(WIDE, cx).py(px(PAD)).flex().flex_col().children(rows)
    }
    /// How he looks and where he is: his silhouettes, his colours, his size and the edge he holds on to.
    fn looks(&self, cx: &mut Context<Self>) -> Div {
        let l = Look::of(cx);
        let h = self.hub.read(cx);
        let c = h.c.clone();
        let thumbs = h.thumbs.as_ref().map(|t| t.1.clone()).unwrap_or_default();
        let wash = move |on: bool| l.ink.opacity(if on { 0.12 } else { 0.0 });
        let cell = |id: (&'static str, usize), name: &'static str, on: bool, (w, hi): (f32, f32)| div().id(id).w(px(w)).h(px(hi)).flex_none().flex().items_center().justify_center().overflow_hidden().rounded(px(8.0))
            .bg(wash(on)).hover(move |d| d.bg(l.ink.opacity(if on { 0.12 } else { 0.07 }))).active(move |d| d.bg(l.ink.opacity(0.16))).aria_label(name);
        let shapes = div().flex().flex_wrap().children(Shape::ALL.into_iter().enumerate().map(|(i, shape)| {
            cell(("menu-shape", i), bruh_lang::tr(shape.title()), c.shape == shape, (CELL.0, CELL.0)).items_end()
                .when_some(thumbs.get(i).cloned(), |d, image| d.child(img(ImageSource::Render(image)).w(px(35.0)).h(px(36.75))))
                .on_click(choose(&self.hub, move |h, _| { h.c.shape = shape; h.react(Mood::Warm); }))
        }));
        // The first is the colours of his mood; in black and white, none is his.
        let colours = div().flex().flex_wrap().children((0..=NAMES.len()).map(|n| {
            let which = n.checked_sub(1);
            let on = !c.mono && if let Some(i) = which { !c.adaptive && c.palette == i } else { c.adaptive };
            let face = match which { Some(i) => img(ImageSource::Render(swatch(i))).size(px(19.0)).into_any_element(), None => glyph("sparkles", 17.0, l.ink).into_any_element() };
            cell(("menu-colour", n), which.map_or(t!("Según su ánimo"), |i| bruh_lang::tr(NAMES[i])), on, (CELL.1, CELL.2)).child(face)
                .on_click(choose(&self.hub, move |h, _| { h.c.adaptive = which.is_none(); h.c.mono = false; if let Some(i) = which { h.c.palette = i; } }))
        }));
        let sizes = div().flex().children(SIZES.into_iter().enumerate().map(|(i, (size, name, _))| {
            let on = (c.spot.size - size).abs() < 0.02;
            cell(("menu-size", i), bruh_lang::tr(name), on, (CELL.2, CELL.2)).child(person_icon(7.0 + 6.0 * size, if on { l.ink } else { l.soft }))
                .on_click(choose(&self.hub, move |h, cx| if h.c.spot.size != size { h.c.spot.size = size; h.before = None; h.restand(cx); }))
        }));
        let places = div().flex().children(EDGES.into_iter().enumerate().map(|(i, perch)| {
            let on = c.spot.perch == perch;
            cell(("menu-place", i), perch.title(), on, (CELL.2, CELL.2)).child(perch_icon(perch, if on { l.ink } else { l.soft }))
                .on_click(choose(&self.hub, move |h, _| if h.c.spot.perch != perch { h.c.spot.perch = perch; h.before = None; h.place_person(true); h.react(Mood::Warm); }))
        }));
        let line = || div().h(px(LINE)).flex().items_center().child(div().w_full().h(px(1.0)).bg(l.ink.opacity(0.10)));
        let row = |name: &'static str, control: Div| div().h(px(30.0)).flex().items_center().child(div().flex_1().pl(px(4.0)).text_size(px(12.0)).text_color(l.soft).child(name)).child(control);
        Self::ground(LOOKS.0, cx).h(px(LOOKS.1)).p(px(7.0)).flex().flex_col()
            .child(shapes).child(line()).child(colours).child(line()).child(row(t!("Tamaño"), sizes)).child(row(t!("Posición"), places))
    }
}
impl Render for MenuView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let l = Look::of(cx);
        let h = self.hub.read(cx);
        let Some(menu) = &h.menu else { return div().into_any_element() };
        let (tab, open, flipped, claimed) = (menu.tab, menu.open, menu.flipped, h.claimed);
        let all = items(tab, claimed);
        let top = fly_top(&all);
        let main_x = EDGE + if flipped && !tab { LOOKS.0 } else { 0.0 };
        let main = self.panel(all, cx).left(px(main_x)).top(px(EDGE));
        let sub = open.map(|_| self.looks(cx).left(px(if flipped { EDGE - 4.0 } else { EDGE + WIDE + 4.0 })).top(px(EDGE + top)));
        div().size_full().relative().font_family(".SystemUIFont").text_size(px(13.0)).text_color(l.ink).child(main).children(sub).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{CELL, Item, LINE, LOOKS, PAD, ROW, fly_top, items, row_top, tall};
    use bruh_figure::Shape;
    #[test]
    fn it_is_short_and_goes_by_groups() {
        let all = items(false, true);
        assert_eq!((all.iter().filter(|i| **i != Item::Line).count(), all.iter().filter(|i| **i == Item::Line).count()), (9, 3));
        assert!(all[0] == Item::Talk && all[7] == Item::Looks && all[11] == Item::Quit);
        assert_eq!(items(false, false).len(), 10);
        assert_eq!((row_top(&all, Item::Talk), row_top(&all, Item::Review)), (PAD, PAD + ROW * 2.0));
        assert_eq!(items(true, false), [Item::Show, Item::Line, Item::Quit]);
    }
    #[test]
    fn how_he_looks_fits_in_its_panel_and_by_the_menu() {
        let (shapes, colours) = (Shape::ALL.len().div_ceil(6) as f32 * CELL.0, (super::NAMES.len() + 1).div_ceil(7) as f32 * CELL.2);
        assert!(CELL.0 * 6.0 <= LOOKS.0 - 16.0 && CELL.1 * 7.0 <= LOOKS.0 - 16.0);
        assert!(shapes + colours + LINE * 2.0 + 60.0 + 14.0 <= LOOKS.1, "{shapes} {colours}");
        let all = items(false, true);
        assert!(fly_top(&all) + LOOKS.1 <= tall(&all));
    }
}
