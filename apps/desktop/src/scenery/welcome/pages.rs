//! The five pages of the welcome, their words and their controls, all white over the water.
use crate::speech::tip::Named as _;
use super::{Account, PAGES, Welcome, beat};
use crate::{feel::{tap, tint}, look::{glyph, icon}};
use bruh_hands::Access;
use gpui::{prelude::*, *};


/// The logo of a client on the water: the ones of one ink are white here.
fn client_mark(client: bruh_core::model::Client) -> Div {
    let drawn = if matches!(client, bruh_core::model::Client::Codex | bruh_core::model::Client::Cursor | bruh_core::model::Client::Claude) { 24.4 } else { 19.2 };
    let at = px((20.0 - drawn) / 2.0);
    let seat = div().relative().size(px(20.0));
    let data = crate::speech::brand::drawing(client);
    if crate::speech::brand::mono(client) { seat.child(svg().data(data).absolute().left(at).top(at).size(px(drawn)).text_color(white())) }
    else { seat.child(img(ImageSource::Image(crate::speech::brand::image(client))).absolute().left(at).top(at).size(px(drawn))) }
}
/// The system's rounded face only answers to a medium weight from just above 500.
const MEDIUM: FontWeight = FontWeight(510.0);
/// A line of text of one size, with the line height of the system font.
fn text(words: impl Into<SharedString>, size: f32, weight: FontWeight) -> Div { div().text_size(px(size)).line_height(px((size * 1.21).round())).font_weight(weight).child(words.into()) }
/// The same words with the soft shadow of the Swift app behind them: copies of them, very faint, around where the shadow falls.
fn shadowed(words: impl Into<SharedString>, size: f32, weight: FontWeight, ink: Hsla, shade: f32, radius: f32, drop: f32) -> Div {
    let words = words.into();
    // Three rings, so that no single copy shows its edge.
    let around = (0..24).map(|i| {
        let (turn, far) = (i as f32 / 24.0 * std::f32::consts::TAU * 5.0, radius * [0.12, 0.3, 0.5][i % 3]);
        text(words.clone(), size, weight).absolute().left(px(turn.cos() * far)).top(px(drop + turn.sin() * far)).w_full().text_color(black().opacity(shade * [0.07, 0.05, 0.03][i % 3]))
    });
    div().relative().text_center().children(around).child(text(words.clone(), size, weight).relative().text_color(ink))
}
fn title(words: &'static str) -> Div { text(words, 28.0, FontWeight::BOLD) }
fn quiet(words: impl Into<SharedString>, size: f32) -> Div { text(words, size, FontWeight::NORMAL).text_color(white().opacity(0.7)) }
fn mark(name: &str) -> AnyElement { glyph(name, 18.0, white()).into_any_element() }

impl Welcome {
    pub(super) fn page_of(&mut self, page: usize, cx: &mut Context<Self>) -> AnyElement {
        match page {
            0 => self.hello(cx), 1 => self.accounts(cx), 2 => self.permissions(cx), 3 => self.manners(cx), _ => self.ready(cx),
        }.into_any_element()
    }

    /// The white button: «Empezar», «Seguir», «Vamos».
    fn forward(&self, words: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        tap(words, move |p, _, _| div().h(px(42.0 * p.scale)).px(px(34.0 * p.scale)).flex().items_center().justify_center().rounded_full().bg(white()).text_color(black())
            .shadow(vec![BoxShadow { color: white().opacity(0.35), offset: point(px(0.0), px(0.0)), blur_radius: px(24.0), spread_radius: px(0.0), inset: false }])
            .child(text(words, 15.0 * p.scale, FontWeight::SEMIBOLD)))
            .h(px(42.0)).aria_label(words).on_click(cx.listener(|me, _, window, cx| me.next(window, cx)))
    }

    fn hello(&mut self, cx: &mut Context<Self>) -> Div {
        // He is 150 wide, and takes 24 less above and below than he is tall.
        let tall = 150.0 * bruh_figure::CANVAS.1 / bruh_figure::CANVAS.0 - 48.0;
        let buddy = div().relative().w(px(150.0)).h(px(tall))
            .child(div().absolute().left_0().top(px(-24.0)).child(self.face.clone()).child(div().absolute().inset_0().occlude()));
        div().flex().flex_col().items_center().gap(px(14.0))
            .child(buddy)
            .child(shadowed(t!("Hola, soy Bruh"), 36.0, FontWeight::BOLD, white(), 0.35, 8.0, 2.0))
            .child(div().w(px(416.0)).child(shadowed(t!("Vivo en tu pantalla. Hablo contigo, controlo tus apps, pongo tu música y escribo por ti."), 14.0, MEDIUM, white().opacity(0.92), 0.4, 4.0, 0.0)))
            .child(div().pt(px(8.0)).child(self.forward(t!("Empezar"), cx)))
    }

    fn accounts(&mut self, cx: &mut Context<Self>) -> Div {
        let ready = self.accounts.iter().filter(|a| **a == Account::Ready).count();
        let summary: SharedString = match ready {
            1 => t!("Ya puedo pensar con una de tus cuentas. Con esa basta.").into(),
            0 if self.accounts.contains(&Account::Checking) => t!("Buscando tus cuentas…").into(),
            0 => t!("Necesito al menos una. Uso tu propia sesión, nunca tu contraseña.").into(),
            n => tf!("Ya puedo pensar con {n} de tus cuentas. Con una basta.", n = n).into(),
        };
        // The ones that are ready go first.
        let mut order: Vec<_> = super::CLIENTS.into_iter().enumerate().collect();
        order.sort_by_key(|(at, _)| match self.accounts[*at] { Account::Ready => 0, Account::Checking => 1, Account::SignedOut => 2, Account::Missing => 3 });
        let cells = order.into_iter().map(|(at, client)| {
            let state = self.accounts[at];
            let end = match state {
                Account::Ready => tick(18.0, cx).into_any_element(),
                Account::Checking => spokes(beat::turn(1.0)).into_any_element(),
                Account::SignedOut => pill(("enter", at), t!("Entrar")).says(tf!("Entrar en {}", client.name()), "")
                    .on_click(cx.listener(move |me, _, _, _| if !crate::clients::open_sign_in(client) { me.body.chimes.play(bruh_system::chime::Chime::Fail) })).into_any_element(),
                Account::Missing => pill(("how", at), t!("Ver cómo")).says(t!("Ver instrucciones"), "").on_click(move |_, _, cx| cx.open_url(client.website())).into_any_element(),
            };
            // Two to a row, the ready ones first.
            let place = self.places[at].value();
            let row = (place / 2.0).floor();
            let (left, top) = if place.fract() == 0.0 { (place % 2.0 * 260.0, row * 52.0) } else {
                let (from, to) = (place.floor(), place.floor() + 1.0);
                let spot = |p: f32| (p % 2.0 * 260.0, (p / 2.0).floor() * 52.0);
                let t = place - from;
                (spot(from).0 + (spot(to).0 - spot(from).0) * t, spot(from).1 + (spot(to).1 - spot(from).1) * t)
            };
            div().absolute().top(px(top)).left(px(left)).w(px(252.0)).h(px(44.0)).px(px(12.0)).flex().items_center().gap(px(10.0)).rounded(px(12.0)).bg(black().opacity(0.38))
                .child(div().w(px(24.0)).flex().justify_center().child(client_mark(client)))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(text(client.name(), 13.0, FontWeight::SEMIBOLD)).child(quiet(state.note(), 11.0).truncate()))
                .child(end)
        }).collect::<Vec<_>>();
        div().flex().flex_col().items_center().gap(px(10.0))
            .child(title(t!("Con qué pienso")))
            .child(shadowed(summary, 13.0, MEDIUM, white().opacity(0.92), 0.4, 4.0, 0.0))
            .child(div().relative().w(px(512.0)).h(px(200.0)).children(cells))
            .child(div().pt(px(6.0)).child(self.forward(t!("Seguir"), cx)))
    }

    fn permissions(&mut self, cx: &mut Context<Self>) -> Div {
        let mut items = vec![
            (0, mark("mouse-pointer-click"), t!("Accesibilidad"), t!("Para señalar y pulsar en tus apps.")),
            (1, mark("square-dashed"), t!("Grabación de pantalla"), t!("Para ver la ventana que tienes delante.")),
        ];
        // Windows gives these without asking and has no dialog for the microphone.
        if self.microphone { items.push((2, mark("mic"), t!("Micrófono"), t!("Para que me hables."))); }
        if cfg!(target_os = "macos") { items.push((3, mark("circle-user-round"), t!("Contactos"), t!("Para escribir a quien nombres."))); }
        let rows = items.into_iter().map(|(at, icon, name, why)| {
            let (on, grown) = (self.granted[at], self.ticks[at].value());
            let end = if on { div().opacity(grown.clamp(0.0, 1.0)).child(tick(20.0 * grown.max(0.05), cx)).into_any_element() }
                else { pill(("allow", at), t!("Permitir")).on_click(cx.listener(move |me, _, _, cx| me.allow(at, cx))).into_any_element() };
            div().w(px(430.0)).h(px(50.0)).px(px(14.0)).flex().items_center().gap(px(12.0)).rounded(px(13.0)).bg(black().opacity(0.38 - 0.13 * grown.clamp(0.0, 1.0)))
                .child(div().w(px(26.0)).flex().justify_center().child(icon))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(text(name, 13.0, FontWeight::SEMIBOLD)).child(quiet(why, 11.5)))
                .child(end)
        }).collect::<Vec<_>>();
        div().flex().flex_col().items_center().gap(px(12.0))
            .child(title(t!("Lo que necesito")))
            .child(div().flex().flex_col().gap(px(8.0)).children(rows))
            .child(div().pt(px(6.0)).child(self.forward(t!("Seguir"), cx)))
    }

    fn manners(&mut self, cx: &mut Context<Self>) -> Div {
        let access = self.body.hands.trust().access();
        let why = match access { Access::Full => t!("Solo pregunto antes de pagar."), Access::Auto => t!("Solo pregunto antes de borrar, enviar o pagar."), Access::Ask => t!("Pregunto antes de usar cada app y cada comando.") };
        let colours = if self.adaptive() { t!("Cada expresión tiene sus colores.") } else { t!("Me quedo con el color que elegiste.") };
        let rows = [(0, if access == Access::Full { "shield-alert" } else { "circle-check" }, if access == Access::Full { t!("Acceso total") } else { t!("Automático") }, why), (1, "speaker.wave.2.fill", t!("Sonidos"), t!("Al enviar, al terminar y cuando te necesito.")), (2, "palette", t!("Cambiar de color con mi ánimo"), colours)].map(|(at, icon, name, why)| {
            let (on, knob) = (match at { 0 => access != Access::Ask, 1 => self.body.chimes.enabled(), _ => self.adaptive() }, self.knobs[at].value());
            div().w(px(470.0)).h(px(54.0)).rounded(px(13.0)).bg(black().opacity(0.38)).child(tap(("manner", at), move |p, _, _| {
                div().w(px(470.0 * p.scale)).h(px(54.0 * p.scale)).px(px(14.0 * p.scale)).flex().items_center().gap(px(12.0 * p.scale))
                    .child(div().w(px(26.0)).flex().justify_center().child(glyph(if cfg!(windows) && at == 1 { "volume-2" } else { icon }, 18.0 * p.scale, white())))
                    .child(div().flex_1().min_w_0().flex().flex_col().gap(px(1.0)).child(text(name, 13.0 * p.scale, FontWeight::SEMIBOLD)).child(quiet(why, 11.5 * p.scale)))
                    .child(switch(knob))
            }).w(px(470.0)).h(px(54.0)).aria_label(SharedString::from(tf!("{name}, {state}", name = name, state = if on { t!("activado") } else { t!("desactivado") }))).on_click(cx.listener(move |me, _, _, cx| me.switch(at, cx))))
        });
        div().flex().flex_col().items_center().gap(px(12.0))
            .child(title(t!("A tu manera")))
            .child(div().flex().flex_col().gap(px(8.0)).children(rows))
            .child(div().pt(px(6.0)).child(self.forward(t!("Seguir"), cx)))
    }

    fn ready(&mut self, cx: &mut Context<Self>) -> Div {
        let tips: [(&str, SharedString); 5] = [
            ("pointer", t!("Haz clic en mí para abrir el chat. Arrástrame a cualquier borde.").into()),
            ("audio-lines", t!("Con el botón de la onda hablamos en vivo, como en una llamada.").into()),
            ("globe", tf!("«Busca recetas en YouTube» se abre en {}.", self.browser).into()),
            ("hash", t!("Escribe # para trabajar en un proyecto y @ para llamar a un agente.").into()),
            ("settings", t!("En Ajustes cambias mi color, el modelo, las cuentas y los permisos.").into()),
        ];
        let tips = tips.map(|(icon, words)| div().flex().items_center().gap(px(10.0))
            .child(div().w(px(20.0)).flex().justify_center().child(glyph(icon, 18.0, white().opacity(0.9))))
            .child(text(words, 13.0, MEDIUM).text_color(white().opacity(0.85))));
        debug_assert_eq!(PAGES, 5);
        div().flex().flex_col().items_center().gap(px(14.0))
            .child(text(t!("Todo listo"), 36.0, FontWeight::BOLD))
            .child(div().p(px(16.0)).flex().flex_col().gap(px(9.0)).rounded(px(16.0)).bg(black().opacity(0.35)).children(tips))
            .child(div().pt(px(6.0)).child(self.forward(t!("Vamos"), cx)))
    }
}

/// The white button at the end of a row.
fn pill(id: impl Into<ElementId>, words: &'static str) -> crate::feel::Tap {
    tap(id, move |p, _, _| div().h(px(26.0 * p.scale)).px(px(12.0 * p.scale)).flex().items_center().justify_center().rounded_full().bg(white().opacity(1.0 - 0.18 * p.light)).text_color(black())
        .child(text(words, 12.0 * p.scale, FontWeight::SEMIBOLD))).h(px(26.0)).aria_label(words)
}
/// A switch that reads well over the water.
fn switch(at: f32) -> Div {
    let green: Hsla = rgb(0x30d158).into();
    div().flex_none().relative().w(px(40.0)).h(px(24.0)).rounded_full().bg(tint(white().opacity(0.28), green, at.clamp(0.0, 1.0)))
        .child(div().absolute().top(px(2.5)).left(px(2.5 + 16.0 * at)).size(px(19.0)).rounded_full().bg(white())
            .shadow(vec![BoxShadow { color: black().opacity(0.3), offset: point(px(0.0), px(1.0)), blur_radius: px(4.0), spread_radius: px(0.0), inset: false }]))
}
/// A filled circle with its tick cut in it, in the green of the system.
fn tick(size: f32, cx: &App) -> Div {
    let dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
    div().flex_none().size(px(size)).rounded_full().bg(rgb(if dark { 0x30d158 } else { 0x34c759 })).flex().items_center().justify_center()
        .child(icon("check").bold(false).size(px(size * 0.6)).text_color(rgb(0x14301b)))
}
/// The small spinner of the system, eight spokes that fade one after another. The sea already draws the window again.
fn spokes(turn: f32) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        let mid = b.origin + point(px(8.0), px(8.0));
        let step = (turn * 8.0) as usize % 8;
        for i in 0..8 {
            let angle = i as f32 / 8.0 * std::f32::consts::TAU;
            let at = |r: f32| mid + point(px(r * angle.cos()), px(r * angle.sin()));
            let mut path = PathBuilder::stroke(px(1.6));
            path.move_to(at(3.6));
            path.line_to(at(7.2));
            let age = (step + 8 - i) % 8;
            if let Ok(path) = path.build() { window.paint_path(path, white().opacity(1.0 - 0.1 * age as f32)); }
        }
    }).size(px(16.0))
}
