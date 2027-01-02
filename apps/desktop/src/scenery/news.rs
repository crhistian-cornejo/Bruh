//! The cards that present something of Bruh over the large chat: a drawing, a line of what it is for and one button that does it.
//! One mould and a list. A new card is one more entry in `CARDS` and the function that draws it: when it appears, how it is
//! remembered, how it closes and how it is found again are the same for all.
use crate::{
    feel::{arrive, ease_out, tap, tint},
    landscape::{self, Landscape},
    look::{self, Look, glyph, text},
    room::{Room, settings::Page},
    sides::geometry::BAR,
    speech::tip::{Edge, tip},
    stage::View,
    symbols::Weight,
};
use bruh_system::prefs::Prefs;
use gpui::{prelude::*, *};

/// The ones already presented, by their id and with a space between them.
const SEEN: &str = "desktopNewsSeen";

/// Where one appears: beside what it is about, and not always over the same words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Spot {
    /// Under the buttons of the chat, at the right.
    Chat,
    /// At the foot of the bar at the left, over the archived ones.
    Rail,
    /// Over the landscape, clear of the field and its buttons.
    Foot,
}

struct Card {
    /// Changes when it has to be told again.
    id: &'static str,
    title: &'static str,
    body: &'static str,
    /// What the button says, and does.
    act: &'static str,
    run: fn(&mut Room, &mut Window, &mut Context<Room>),
    /// Whether it is of use to this person now: nobody is told of what they already have.
    fits: fn(&Room) -> bool,
    spot: Spot,
    picture: fn(&mut Window, &mut App) -> Div,
}

/// In the order in which they are told, one each time Bruh is opened.
const CARDS: &[Card] = &[
    Card {
        id: "split-threads-v1",
        title: mark!("Dos hilos a la vez"),
        body: mark!("Arrastra otro hilo de la barra a cualquier borde del chat, o divídelo desde su menú de tres puntos."),
        act: mark!("Dividir ahora"),
        run: |room, _, cx| room.split_right(cx),
        fits: |room| room.desk.read(|s| s.talks().nth(1).is_some()),
        spot: Spot::Chat,
        picture: split_threads,
    },
    Card {
        id: "agents-v1",
        title: mark!("Tu propio equipo"),
        body: mark!("Dale a cada agente un nombre, una tarea y un modelo. Trabajan en paralelo mientras tú sigues con lo tuyo."),
        act: mark!("Crear agente"),
        run: |room, window, cx| room.create_agent(window, cx),
        fits: |room| room.desk.read(|s| s.crew.members.is_empty()),
        spot: Spot::Rail,
        picture: agents,
    },
    Card {
        id: "canvas-v1",
        title: mark!("Diseña en el lienzo"),
        body: mark!("Pide una página, una app o un componente y edítalo junto al chat. Conecta imágenes y notas como referencia."),
        act: mark!("Abrir el lienzo"),
        run: |room, _, cx| room.open_canvas(cx),
        fits: |room| room.parts.canvas.cards.is_empty(),
        spot: Spot::Rail,
        picture: canvas_board,
    },
    Card {
        id: "backdrop-v1",
        title: mark!("Cambia el paisaje"),
        body: mark!("Bosque, desierto, invierno… Elige el fondo del chat y cuánto se nota detrás de tus conversaciones."),
        act: mark!("Elegir fondo"),
        run: |room, window, cx| room.configure(Some(Page::Look), window, cx),
        fits: |_| true,
        spot: Spot::Foot,
        picture: backdrops,
    },
];

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// Only for the scripts, which photograph other things.
    #[default]
    Disabled,
    /// Whether there is something to tell is decided the first time there is where to tell it.
    Unseen,
    Requested,
    Visible,
    Closed,
}

#[derive(Default, Clone, Copy, Debug)]
pub(super) struct State {
    phase: Phase,
    at: usize,
    /// Asked for from the menu: then all of them can be gone through.
    all: bool,
}

fn seen(prefs: &Prefs, id: &str) -> bool { prefs.text(SEEN).split(' ').any(|one| one == id) }

impl State {
    /// `preview` is the card a script wants, counted from one.
    pub(super) fn start(scripted: bool, preview: Option<usize>) -> Self {
        let at = preview.map_or(0, |n| n.saturating_sub(1).min(CARDS.len() - 1));
        State { phase: if preview.is_some() { Phase::Requested } else if scripted { Phase::Disabled } else { Phase::Unseen }, at, all: false }
    }

    pub(super) fn reopen(&mut self) {
        if self.phase == Phase::Disabled { return; }
        *self = State { phase: Phase::Requested, at: 0, all: true };
    }

    /// The first one nobody told yet and that is of use, or none until Bruh is opened again.
    fn choose(&mut self, prefs: &Prefs, fits: impl Fn(&Card) -> bool) {
        match CARDS.iter().position(|card| !seen(prefs, card.id) && fits(card)) {
            Some(at) => self.at = at,
            None => self.phase = Phase::Closed,
        }
    }

    /// What a script or the menu shows was not told by itself: it stays to be told.
    fn present(&mut self, prefs: &Prefs) {
        if self.phase == Phase::Unseen {
            let id = CARDS[self.at].id;
            if !seen(prefs, id) { prefs.set(SEEN, format!("{} {id}", prefs.text(SEEN)).trim()); }
        }
        self.phase = Phase::Visible;
    }
}

pub(super) fn over(room: &mut Room, window: &mut Window, cx: &mut Context<Room>) -> Option<AnyElement> {
    let phase = room.parts.scenery.news.phase;
    if matches!(phase, Phase::Disabled | Phase::Closed) { return None; }
    let stage = &room.parts.stage;
    if !stage.roomy() || stage.view() != View::Chat || room.side.is_some() {
        if phase == Phase::Visible { room.parts.scenery.news.phase = Phase::Closed; }
        return None;
    }
    let scenery = &room.parts.scenery;
    let size = window.viewport_size();
    if scenery.opening_splash || scenery.splash.is_some() || scenery.welcome.is_some()
        || stage.moving || stage.turn.is_some() || !room.parts.sides.clear() || room.parts.sides.drawn.is_some()
        || size.width < px(318.0) || size.height < px(382.0)
        || crate::parts::covered(room, cx) || !stage.in_sight() {
        return None;
    }
    if phase != Phase::Visible {
        let mut news = room.parts.scenery.news;
        let prefs = &super::kept(cx).prefs;
        if phase == Phase::Unseen { news.choose(prefs, |card| (card.fits)(room)); }
        if news.phase != Phase::Closed { news.present(prefs); }
        room.parts.scenery.news = news;
        if news.phase == Phase::Closed { return None; }
    }
    // Without the bar, or in a low window, the corner of the chat has room for any.
    let spot = match CARDS[room.parts.scenery.news.at].spot {
        Spot::Rail if room.parts.sides.rail.value() < 1.0 || size.height < px(560.0) => Spot::Chat,
        Spot::Foot if room.divided() || size.width < px(1180.0) => Spot::Chat,
        spot => spot,
    };
    Some(card(room.parts.scenery.news, spot, window, cx).into_any_element())
}

fn card(state: State, spot: Spot, window: &mut Window, cx: &mut Context<Room>) -> Div {
    let l = Look::of(cx);
    let what = &CARDS[state.at];
    let close = look::round("desktop-news-close", "x", t!("Cerrar"), cx)
        .tab_index(0).rounded_full().focus_visible(|s| s.border_1().border_color(l.hue)).on_click(cx.listener(|room, _, _, cx| {
            room.parts.scenery.news.phase = Phase::Closed;
            cx.stop_propagation();
            cx.notify();
        }));
    let next = state.all.then(|| div().flex().flex_none().items_center()
        .child(div().text_size(text::SMALL).text_color(l.soft).child(format!("{}/{}", state.at + 1, CARDS.len())))
        .child(tip("tip desktop-news-next", t!("Siguiente")).edge(Edge::Trailing).child(look::round("desktop-news-next", "chevron-right", t!("Siguiente"), cx)
            .on_click(cx.listener(|room, _, _, cx| {
                let news = &mut room.parts.scenery.news;
                news.at = (news.at + 1) % CARDS.len();
                cx.stop_propagation();
                cx.notify();
            })))));
    let run = what.run;
    let done = tap("desktop-news-done", move |press, _, _| {
        div().w(relative(press.scale)).h(px(34.0 * press.scale)).flex().items_center().justify_center()
            .rounded(px(9.0)).bg(tint(l.ink, l.paper, 0.08 * press.light)).text_color(l.paper)
            .text_size(text::BODY).font_weight(FontWeight::SEMIBOLD).child(bruh_lang::tr(what.act))
    }).h(px(34.0)).w_full().tab_index(1).rounded(crate::look::corner::ROW).focus_visible(|s| s.border_1().border_color(l.hue))
        .aria_label(bruh_lang::tr(what.act)).on_click(cx.listener(move |room, _, window, cx| {
            room.parts.scenery.news.phase = Phase::Closed;
            cx.stop_propagation();
            run(room, window, cx);
            cx.notify();
        }));

    let picture = (what.picture)(window, cx);
    let card = look::floating(&l, 20.0, 0.09).id("desktop-news").tab_group().occlude().w(px(if spot == Spot::Rail { BAR - 20.0 } else { 286.0 })).p(px(if spot == Spot::Rail { 9.0 } else { 12.0 })).flex().flex_col()
        .shadow(vec![look::shadow(0.16, 15.0, 5.0)])
        .child(picture)
        .child(div().mt(px(8.0)).pl(px(2.0)).w_full().flex().items_center().justify_between()
            .child(div().flex_1().min_w_0().text_size(text::TITLE).font_weight(FontWeight::SEMIBOLD)
                .text_color(l.ink).child(bruh_lang::tr(what.title))).children(next).child(close))
        .child(div().px(px(2.0)).mt(px(2.0)).mb(px(12.0)).text_size(text::BODY).line_height(px(18.0))
            .text_color(l.soft).child(bruh_lang::tr(what.body)))
        .child(done);
    // From the edge it is against. Going through them, each comes in at its place.
    let from = point(0.0, if spot == Spot::Chat { -10.0 } else { 10.0 });
    let card = if cx.reduce_motion() { card.into_any_element() }
        else { arrive(SharedString::from(format!("desktop-news-{}", what.id)), card, 0.28, from, ease_out).into_any_element() };
    let at = div().absolute();
    match spot {
        Spot::Chat => at.right(px(16.0)).top(px(54.0)),
        Spot::Rail => at.left(px(10.0)).bottom(px(90.0)),
        Spot::Foot => at.right(px(16.0)).bottom(px(112.0)),
    }.child(card)
}

// MARK: The drawings. The same in the light and in the dark, as a printed plate: an engraved landscape in the two tones of the
// card, a miniature of the real thing over it, and one accent on what matters.

/// The plate all of them stand on.
fn plate(which: Landscape, ink: [u8; 3], ground: u32, window: &mut Window, cx: &mut App) -> Div {
    let engraving = window.use_keyed_state(SharedString::from(format!("news-engraving-{which:?}")), cx, move |_, _| landscape::thumbnail(which, ink, false, 2));
    div().relative().w_full().h(px(130.0)).rounded(px(8.0)).overflow_hidden().bg(rgb(ground))
        .child(img(engraving.read(cx).clone()).absolute().size_full().object_fit(ObjectFit::Cover))
}

/// The middle of a plate, as wide as the narrowest one: what is drawn in it is whole in the bar too.
fn middle() -> Div { div().absolute().top_0().h_full().w(px(204.0)).left(relative(0.5)).ml(px(-102.0)) }

fn pointer(x: f32, y: f32, colour: Hsla) -> Div {
    div().absolute().left(px(x)).top(px(y)).child(glyph("mouse-pointer-2", 20.0, colour).weight(Weight::Fill))
}

/// The bar with the three buttons of a window.
fn bar(ink: Hsla) -> Div {
    div().h(px(12.0)).w_full().flex_none().flex().items_center().pl(px(5.0)).gap(px(2.0)).bg(ink.opacity(0.07))
        .children([0.36, 0.24, 0.16].map(|alpha| div().size(px(3.0)).rounded_full().bg(ink.opacity(alpha))))
}

fn split_threads(window: &mut Window, cx: &mut App) -> Div {
    let ink: Hsla = rgb(0x333749).into();
    let blue: Hsla = rgb(0x6355bd).into();
    let rail = div().w(px(33.0)).h_full().flex_none().bg(ink.opacity(0.045)).flex().flex_col()
        .px(px(4.0)).pt(px(6.0)).gap(px(5.0))
        .child(stroke(19.0, ink.opacity(0.24)))
        .child(div().h(px(8.0)).rounded(px(3.0)).bg(blue.opacity(0.18)).flex().items_center()
            .pl(px(3.0)).child(stroke(16.0, blue.opacity(0.72))))
        .child(stroke(15.0, ink.opacity(0.23)));
    let desktop = div().absolute().left(px(44.0)).top(px(19.0)).w(px(172.0)).h(px(87.0))
        .rounded(px(7.0)).overflow_hidden().bg(rgb(0xfbfafc)).shadow(vec![look::shadow(0.20, 8.0, 4.0)])
        .flex().flex_col().child(bar(ink))
        .child(div().flex_1().min_h_0().flex().child(rail).child(thread(ink, false)).child(thread(blue, true)));
    plate(Landscape::Usual, [59, 70, 106], 0xd8deef, window, cx).child(desktop).child(pointer(190.0, 78.0, blue))
}

/// Three of them at work, each with its face and how far it is.
fn agents(window: &mut Window, cx: &mut App) -> Div {
    let ink: Hsla = rgb(0x2f3d38).into();
    let row = |tone: u32, name: f32, task: f32, done: f32| {
        let tone: Hsla = rgb(tone).into();
        let eye = || div().w(px(2.5)).h(px(5.0)).rounded_full().bg(white());
        div().h(px(29.0)).w_full().flex().items_center().gap(px(7.0)).px(px(8.0))
            .child(div().size(px(19.0)).flex_none().rounded(px(6.5)).bg(tone).flex().items_center().justify_center().gap(px(3.5)).child(eye()).child(eye()))
            .child(div().flex_1().flex().flex_col().gap(px(4.0)).child(stroke(name, ink.opacity(0.66))).child(stroke(task, ink.opacity(0.26))))
            .child(div().w(px(34.0)).h(px(4.0)).flex_none().rounded_full().bg(ink.opacity(0.11)).child(div().w(px(34.0 * done)).h_full().rounded_full().bg(tone)))
    };
    let desktop = div().absolute().left(px(22.0)).top(px(16.0)).w(px(160.0)).rounded(px(9.0)).overflow_hidden().bg(rgb(0xfafcfa)).py(px(4.0))
        .shadow(vec![look::shadow(0.20, 8.0, 4.0)]).flex().flex_col()
        .child(row(0x2f8f6b, 38.0, 62.0, 0.8)).child(div().mx(px(8.0)).h(px(1.0)).bg(ink.opacity(0.07)))
        .child(row(0xc8703a, 30.0, 52.0, 0.45)).child(div().mx(px(8.0)).h(px(1.0)).bg(ink.opacity(0.07)))
        .child(row(0x6355bd, 44.0, 58.0, 0.2));
    plate(Landscape::Forest, [52, 92, 76], 0xd6e6dc, window, cx).child(middle().child(desktop))
}

/// A reference, tied to the page that came out of it.
fn canvas_board(window: &mut Window, cx: &mut App) -> Div {
    let ink: Hsla = rgb(0x4a3a30).into();
    let hot: Hsla = rgb(0xb8541f).into();
    let sheet = |x: f32, y: f32, w: f32, h: f32| div().absolute().left(px(x)).top(px(y)).w(px(w)).h(px(h)).rounded(px(6.0)).bg(rgb(0xfffcf8)).shadow(vec![look::shadow(0.18, 7.0, 3.0)]);
    let picture = sheet(6.0, 20.0, 58.0, 44.0).p(px(4.0)).child(div().size_full().rounded(px(3.0)).overflow_hidden()
        .bg(linear_gradient(180.0, linear_color_stop(rgb(0xf0a56b), 0.0), linear_color_stop(rgb(0xb8541f), 1.0))));
    let note = sheet(14.0, 80.0, 50.0, 30.0).bg(rgb(0xffe9b8)).p(px(7.0)).flex().flex_col().gap(px(5.0)).child(stroke(32.0, ink.opacity(0.5))).child(stroke(22.0, ink.opacity(0.3)));
    let tie = |y: f32, h: f32, top: bool| div().absolute().left(px(64.0)).top(px(y)).h(px(h)).border_color(hot.opacity(0.75))
        .map(|d| if top { d.border_t_1().border_r_1().rounded_tr(px(8.0)) } else { d.border_b_1().border_r_1().rounded_br(px(8.0)) }).w(px(16.0));
    let page = sheet(94.0, 15.0, 102.0, 98.0).border_1().border_color(hot).overflow_hidden().flex().flex_col().child(bar(ink))
        .child(div().p(px(8.0)).flex().flex_col().gap(px(5.0))
            .child(stroke(52.0, ink.opacity(0.7))).child(stroke(70.0, ink.opacity(0.26)))
            .child(div().w(px(30.0)).h(px(9.0)).rounded(px(3.0)).bg(hot))
            .child(div().mt(px(3.0)).flex().gap(px(5.0)).children([0.16, 0.11, 0.07].map(|a| div().flex_1().h(px(24.0)).rounded(px(3.0)).bg(ink.opacity(a))))));
    plate(Landscape::Desert, [150, 98, 66], 0xf4e3d3, window, cx)
        .child(middle().child(tie(43.0, 22.0, true)).child(tie(65.0, 30.0, false))
            .child(div().absolute().left(px(79.0)).top(px(64.0)).w(px(15.0)).h(px(1.0)).bg(hot.opacity(0.75)))
            .child(picture).child(note).child(page).child(pointer(178.0, 90.0, hot)))
}

/// Four of the real ones, side by side, with one chosen.
fn backdrops(window: &mut Window, cx: &mut App) -> Div {
    let places: [(Landscape, [u8; 3], u32); 4] = [
        (Landscape::Winter, [70, 104, 136], 0xdde9f3), (Landscape::Forest, [52, 92, 76], 0xd6e6dc),
        (Landscape::Desert, [150, 98, 66], 0xf4e3d3), (Landscape::Observatory, [92, 78, 140], 0xe2dcf1),
    ];
    let tile = |n: usize, window: &mut Window, cx: &mut App| {
        let (which, ink, ground) = places[n];
        let chosen = n == 1;
        div().flex_1().h_full().p(px(2.0)).rounded(px(10.0)).border_2().border_color(if chosen { rgb(0x2f8f6b).into() } else { transparent_black() })
            .child(plate(which, ink, ground, window, cx).h_full().rounded(px(6.0)))
    };
    let row = |a: usize, window: &mut Window, cx: &mut App| div().flex_1().min_h_0().flex().gap(px(2.0)).child(tile(a, window, cx)).child(tile(a + 1, window, cx));
    div().w_full().h(px(130.0)).flex().flex_col().gap(px(2.0)).child(row(0, window, cx)).child(row(2, window, cx))
}

fn stroke(width: f32, colour: Hsla) -> Div {
    div().w(px(width)).h(px(2.5)).rounded_full().bg(colour)
}

fn thread(ink: Hsla, target: bool) -> Div {
    div().flex_1().min_w_0().h_full().p(px(6.0)).flex().flex_col().gap(px(5.0))
        .when(target, |d| d.bg(ink.opacity(0.08)).border_l_1().border_color(ink.opacity(0.65)))
        .child(stroke(if target { 30.0 } else { 23.0 }, ink.opacity(0.69)))
        .child(div().self_end().mt(px(2.0)).w(px(if target { 32.0 } else { 25.0 })).h(px(7.0))
            .rounded(px(3.0)).bg(ink.opacity(0.18)))
        .child(stroke(40.0, ink.opacity(0.38)))
        .child(stroke(if target { 23.0 } else { 31.0 }, ink.opacity(0.28)))
        .child(div().flex_1())
        .child(div().w_full().h(px(7.0)).rounded_full().bg(ink.opacity(0.10)))
}

#[cfg(test)]
mod tests {
    // Not `*`: it would bring the `test` of GPUI over the one of Rust.
    use super::{CARDS, Phase, Prefs, SEEN, State, seen};

    #[test]
    fn each_opening_tells_one_and_none_twice() {
        let prefs = Prefs::memory();
        // As the first version left it, with only one.
        prefs.set(SEEN, "split-threads-v1");
        let mut told = vec![];
        for _ in 0..CARDS.len() {
            let mut news = State::start(false, None);
            news.choose(&prefs, |_| true);
            if news.phase == Phase::Closed { break; }
            news.present(&prefs);
            told.push(CARDS[news.at].id);
        }
        assert_eq!(told, ["agents-v1", "canvas-v1", "backdrop-v1"]);
        let mut quiet = State::start(false, None);
        quiet.choose(&prefs, |_| true);
        assert_eq!(quiet.phase, Phase::Closed);
        quiet.reopen();
        assert!(quiet.phase == Phase::Requested && quiet.all && quiet.at == 0);
    }

    #[test]
    fn what_someone_already_has_is_skipped_and_not_spent() {
        let prefs = Prefs::memory();
        let mut news = State::start(false, None);
        news.choose(&prefs, |card| card.id == "canvas-v1");
        news.present(&prefs);
        assert_eq!(prefs.text(SEEN), "canvas-v1");
        assert!(!seen(&prefs, "agents-v1"));
    }

    #[test]
    fn scripts_ask_for_theirs_and_leave_no_trace() {
        let prefs = Prefs::memory();
        let mut quiet = State::start(true, None);
        quiet.reopen();
        assert_eq!(quiet.phase, Phase::Disabled);
        let mut third = State::start(true, Some(3));
        assert_eq!((third.phase, third.at), (Phase::Requested, 2));
        third.present(&prefs);
        assert_eq!(prefs.text(SEEN), "");
    }

    #[test]
    fn no_two_cards_share_an_id() {
        for (n, card) in CARDS.iter().enumerate() {
            assert!(!card.id.contains(' ') && CARDS[..n].iter().all(|other| other.id != card.id));
        }
    }
}
