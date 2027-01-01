//! The sheet at the right: the name of the page over it, with back and forward, and what each page sets.
use crate::hotkeys::{self, Act, Choice, EVERYWHERE, INSIDE, Keys, Recording};
use crate::{feel::tap, speech::tip::Named as _};
use super::{kit, *};
use bruh_system::{chime::{Board, Style, Timbre}, login::{self, Login}};
use bruh_voice::{Credit, VOICES};

const TAKEN: &str = mark!("La está usando otra app.");

impl Room {
    pub(super) fn settings_sheet(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let page = self.page;
        *cx.default_global::<kit::Lit>() = kit::Lit(self.parts.sides.nav.lit, self.parts.sides.nav.seek.then(|| self.parts.sides.nav.scroll.clone()));
        let body: Vec<AnyElement> = match page {
            Page::Accounts => self.accounts(window, cx), Page::General => self.general(window, cx), Page::Look => vec![crate::scenery::settings(self, window, cx)],
            Page::Avatar => crate::float::settings(self, window, cx).into_iter().collect(), Page::Memory => self.memory(cx), Page::Projects => self.projects(window, cx), Page::Companion => self.companion(window, cx), Page::Connectors => { let mut all = self.connectors(window, cx); all.extend(self.vault_page(window, cx)); all }
            Page::Sound => self.sounds(window, cx), Page::Music => crate::tunes::settings(self, window, cx), Page::Trust => self.trust(window, cx), Page::Phone => self.phone_group(window, cx),
            Page::Computer => self.computer_settings(window, cx), Page::Automations => self.automations(window, cx), Page::Live => self.live_page(window, cx), Page::Keys => self.keys_page(cx),
        };
        let width = match page { Page::Look => 848.0, Page::General => 760.0, _ => 660.0 };
        let above = (page == Page::Look).then(|| div().flex_none().w_full().px(px(24.0)).pt(px(8.0)).pb(px(8.0)).flex().justify_center().child(div().w_full().max_w(px(width)).child(crate::scenery::above(self, window, cx))));
        let nav = &self.parts.sides.nav;
        let arrow = |id: &'static str, symbol: &'static str, on: bool, (words, keys): (&'static str, &'static str), back: bool, cx: &mut Context<Self>| {
            let body = tap(id, move |p, _, _| {
                let hover = if on { p.light } else { 0.0 };
                let scale = if on { p.scale } else { 1.0 };
                div().size(px(28.0 * scale)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(0.08 * hover))
                    .child(glyph(symbol, 16.0 * scale, l.ink.opacity(if on { 0.85 + 0.15 * hover } else { 0.28 })).fixed(!on))
            }).size(px(28.0)).when(!on, |t| t.cursor_default())
                .when(on, |d| d.on_click(cx.listener(move |room, _, _, cx| room.step_page(back, cx))));
            crate::speech::tip(id, words).keys(keys).below().child(body)
        };
        let (behind, ahead) = (!nav.past.is_empty(), !nav.next.is_empty());
        // No ground of its own: the window is glass. What scrolls is cut under the header.
        let header = div().flex_none().h(px(crate::sides::geometry::HEAD)).flex().items_center().gap(px(8.0)).px(px(16.0)).window_control_area(WindowControlArea::Drag)
            .child(div().flex().items_center().gap(px(4.0)).h(px(32.0))
                .child(arrow("page-back", "chevron-left", behind, (t!("Atrás"), "⌘["), true, cx)).child(arrow("page-ahead", "chevron-right", ahead, (t!("Adelante"), "⌘]"), false, cx)))
            .child(div().text_size(px(17.0)).font_weight(FontWeight::MEDIUM).child(page.title()));
        div().flex_1().min_w_0().h_full().flex().flex_col()
            .child(header).children(above)
            .child(div().id(("sheet", page as usize)).track_scroll(&self.parts.sides.nav.scroll).on_scroll(cx.listener(|room, _, _, _| room.parts.sides.nav.seek = false)).flex_1().min_h_0().overflow_y_scroll().pt(px(8.0)).pb(px(24.0)).px(px(24.0)).flex().flex_col().items_center()
                .child(div().w_full().max_w(px(width)).flex_none().flex().flex_col().gap(px(24.0)).children(body))).into_any_element()
    }
    /// The row the search has just found.
    pub(super) fn lit(&self, name: &str) -> bool { self.parts.sides.nav.lit == Some(name) }

    fn general(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        let at_login = self.parts.sides.nav.login;
        let quiet = self.desk.read(|s| s.prefs.quiet);
        let login = kit::switch("login", at_login != Login::Off, window, cx, |room, on, _, cx| { let done = login::set(on).map(|_| ()); room.parts.sides.nav.login = login::state(); room.say(done, cx); });
        let notices = kit::switch("notes", !quiet, window, cx, |room, on, _, _| room.desk.prefer(|p| p.quiet = !on));
        let cap = {
            let now = self.desk.read(|s| s.prefs.crew_cap);
            let options = [(0, t!("Sin tope")), (200, t!("200 mil tokens")), (500, t!("500 mil tokens")), (1_000, t!("1 millón de tokens")), (3_000, t!("3 millones de tokens"))].map(|(n, w): (u64, &str)| (SharedString::from(n.to_string()), SharedString::from(w))).to_vec();
            kit::menu("crew-cap", "crew-cap", options, now.to_string().into(), cx, |room, _, n, _| { let n = n.parse().unwrap_or(0); room.desk.prefer(|p| p.crew_cap = n); })
        };
        let revive = kit::switch("revive", self.desk.read(|s| s.prefs.revive), window, cx, |room, on, _, _| room.desk.prefer(|p| p.revive = on));
        let await_quota = kit::switch("await-quota", self.desk.read(|s| s.prefs.await_quota), window, cx, |room, on, _, _| room.desk.prefer(|p| p.await_quota = on));
        let terminal_on = self.desk.read(|s| s.prefs.terminal);
        let terminal = kit::switch("terminal-talk", terminal_on, window, cx, |room, on, _, cx| { let done = room.desk.set_terminal(on); room.say(done, cx); });
        // With spaces in it, as the shell wants it.
        let order = std::env::current_exe().map(|p| format!("\"{}\" chat", p.display())).unwrap_or_default();
        let to_copy = terminal_on.then(|| { let copied = order.clone(); kit::row(t!("Orden para la terminal"), order, None, Some(kit::button("terminal-copy", t!("Copiar"), false, cx).on_click(move |_, _, cx| crate::shortcuts::copy(copied.clone(), cx)).into_any_element()), false, cx) });
        let prompt_suggestions = kit::switch("prompt-suggestions", crate::typing::prompts::enabled(self), window, cx, |room, on, _, cx| {
            room.body.prefs.set(crate::typing::prompts::PREF, on);
            if on && let Some(id) = room.chat.clone() && !room.live() { room.desk.suggest_prompts(&id); }
            cx.notify();
        });
        let pulls_here = self.kept(crate::pulls::links::PREF, true, window, cx);
        let in_one = self.kept(crate::speech::IN_ONE, true, window, cx);
        let (process, percent, colour, alerts, duet) = (self.kept("verbose", false, window, cx), self.kept("barPercent", false, window, cx), self.kept("barColour", false, window, cx), self.kept(crate::usage::ALERTS_PREF, true, window, cx), self.kept("duetCreditShown", true, window, cx));
        let (themes, backdrop, swatch) = crate::scenery::general(self, window, cx);
        let to_look = div().id("to-look").w_full().min_h(px(64.0)).px(px(16.0)).py(px(8.0)).flex().items_center().gap(px(12.0))
            .focusable().tab_stop(true).aria_label(t!("Fondo del chat")).cursor_pointer()
            .when(self.lit("Fondo del chat"), |d| d.bg(kit::accent(cx).opacity(0.18)))
            .hover(move |s| s.bg(l.ink.opacity(0.05))).focus_visible(move |s| s.bg(l.ink.opacity(0.09)))
            .child(swatch)
            .child(div().flex_1().min_w_0().flex().flex_col().gap(px(2.0))
                .child(div().text_size(px(13.0)).line_height(px(16.0)).child(t!("Fondo del chat")))
                .child(div().truncate().text_size(px(12.0)).line_height(px(16.0)).text_color(l.soft).child(backdrop)))
            .child(glyph("chevron-right", 16.0, l.soft))
            .on_click(cx.listener(|room, _, _, cx| room.open_page(Page::Look, cx))).into_any_element();
        let icons_control = icon_style_picker(window, cx);
        let (letters, corners) = (crate::dressing::letters(cx), crate::dressing::corners(cx));
        let pointer = kit::switch("own-pointer", self.body.prefs.on("ownPointer", true), window, cx, |room, on, _, _| { room.body.prefs.set("ownPointer", on); crate::cursor::wear(on); });
        let crew_dock = self.kept(crate::crew::dock::PREF, true, window, cx);
        let zoom = kit::menu("zoom", crate::zoom::KEY, crate::zoom::STEPS.map(|p| (p.to_string().into(), format!("{p} %").into())).to_vec(), crate::zoom::percent().to_string().into(), cx, |room, key, choice, cx| {
            let Ok(percent) = choice.parse::<u32>() else { return };
            room.body.prefs.set(key, percent);
            crate::zoom::choose(percent as f64);
            crate::stage::zoomed(room, cx);
        });
        // Each language by its own name, whatever the one of now.
        let chosen = Some(self.body.prefs.text("language")).filter(|c| bruh_lang::Lang::of(c).is_some()).unwrap_or("auto".into());
        let language = kit::menu("language", "language", vec![("auto".into(), t!("Automático").into()), ("es".into(), "Español".into()), ("en".into(), "English".into()), ("zh".into(), "简体中文".into())], chosen.into(), cx, |room, key, choice, cx| {
            room.body.prefs.set(key, choice);
            bruh_lang::set(bruh_lang::choose(choice));
            room.say_in_the_new_language(cx);
        });
        let auto_archive = kit::menu("auto-archive", crate::archive::AUTO_KEY, crate::archive::auto_options(), crate::archive::auto_hours(self).to_string().into(), cx, |room, key, choice, cx| {
            room.body.prefs.set(key, choice);
            cx.notify();
        });
        let auto_chats = (crate::archive::auto_hours(self) > 0).then(|| {
            let control = kit::switch(crate::archive::CHATS_KEY, crate::archive::chats_too(self), window, cx, |room, on, _, cx| { room.body.prefs.set(crate::archive::CHATS_KEY, on); cx.notify(); });
            kit::row(t!("Archivar también los chats"), t!("Apagado, los chats sin carpeta solo los archivas tú."), None, Some(control), self.lit("Archivar también los chats"), cx)
        });
        let sums = kit::menu("auto-compact", "auto-compact", crate::room::panel::head::choices(), crate::room::panel::head::choice(self.desk.read(|s| s.prefs.sums())).into(), cx, |room, _, choice, cx| crate::room::panel::head::choose(room, choice, cx));
        let welcome = kit::button("welcome", t!("Abrir"), false, cx).on_click(cx.listener(|room, _, window, cx| crate::scenery::welcome(room, window, cx))).into_any_element();
        let splash = kit::button("start-splash", t!("Ver"), false, cx).on_click(cx.listener(|room, _, _, cx| crate::scenery::splash(room, false, None, cx))).into_any_element();
        let replay_intro = kit::button("replay-splash-onboarding", t!("Ver de nuevo"), false, cx).on_click(cx.listener(|room, _, _, cx| crate::scenery::replay_intro(room, cx))).into_any_element();
        let login_note = if at_login == Login::Waiting { t!("Falta permitirlo en los ajustes del sistema.") } else { "" };
        vec![
            kit::group(t!("Apariencia"), None, vec![
                kit::row(t!("Tema"), "", None, Some(themes.into_any_element()), self.lit("Tema"), cx),
                to_look,
            ], "", cx).into_any_element(),
            kit::group(t!("Interfaz"), None, vec![
                kit::row(t!("Zoom"), "", None, Some(zoom), self.lit("Zoom"), cx),
                kit::row(t!("Tipo de letra"), t!("La del código no cambia."), None, Some(letters), self.lit("Tipo de letra"), cx),
                kit::row(t!("Esquinas"), "", None, Some(corners), self.lit("Esquinas"), cx),
                kit::row(t!("Iconos"), "", None, Some(icons_control), self.lit("Iconos"), cx),
                kit::row(t!("Puntero de Bruh"), t!("La flecha con su cara dentro de la app."), None, Some(pointer), self.lit("Puntero de Bruh"), cx),
                kit::row(t!("Dock de agentes"), t!("En el borde izquierdo al ocultar la barra lateral."), None, Some(crew_dock), self.lit("Dock de agentes"), cx),
            ], "", cx).into_any_element(),
            kit::group(t!("Comportamiento"), None, vec![
                kit::row(t!("Idioma"), "", None, Some(language), self.lit("Idioma"), cx),
                kit::row(t!("Abrir al iniciar sesión"), login_note, None, Some(login), self.lit("Abrir al iniciar sesión"), cx),
                kit::row(t!("Avisarme cuando termine"), t!("Con una notificación si no ves el chat. Apagado, con su burbuja."), None, Some(notices), self.lit("Avisarme cuando termine"), cx),
                kit::row(t!("Retomar al abrir"), t!("Sigue solo las tareas que quedaron a medias."), None, Some(revive), self.lit("Retomar al abrir"), cx),
                kit::row(t!("Seguir cuando vuelva la cuota"), t!("Retoma solo lo que se quedó a medias por falta de cuota."), None, Some(await_quota), self.lit("Seguir cuando vuelva la cuota"), cx),
                kit::row(t!("Abrir las pull requests en Bruh"), t!("Al pulsar su enlace. Apagado, se abren en GitHub."), None, Some(pulls_here), self.lit("Abrir las pull requests en Bruh"), cx),
                kit::row(t!("Mostrar el proceso"), t!("Razonamiento, comandos y cambios de código."), None, Some(process), self.lit("Mostrar el proceso"), cx),
                kit::row(t!("Juntar los pasos"), t!("Todo el trabajo en una línea, con su tiempo. Lo que dice por el camino queda dentro."), None, Some(in_one), self.lit("Juntar los pasos"), cx),
                kit::row(t!("Sugerencias de respuesta"), t!("Propone el siguiente mensaje dentro del campo, en el idioma del hilo."), None, Some(prompt_suggestions), self.lit("Sugerencias de respuesta"), cx),
                kit::row(t!("Compactar el contexto"), t!("Resume lo anterior al llegar a esa parte de la memoria del modelo."), None, Some(sums), self.lit("Compactar el contexto"), cx),
                kit::row(t!("Tope de los subagentes"), t!("Lo que gastan entre todos en una tarea. Al llegar, se detienen."), None, Some(cap), self.lit("Tope de los subagentes"), cx),
                kit::row(t!("Archivar por inactividad"), t!("Las conversaciones de tus carpetas. Las ancladas se quedan."), None, Some(auto_archive), self.lit("Archivar por inactividad"), cx)].into_iter().chain(auto_chats).collect(), "", cx).into_any_element(),
            kit::group(t!("Terminal"), None, vec![kit::row(t!("Hablar desde la terminal"), t!("Con tus agentes y grupos, con Bruh abierto. Cualquier programa de tu usuario podrá escribirles como si fueras tú."), None, Some(terminal), self.lit("Hablar desde la terminal"), cx)].into_iter().chain(to_copy).collect(), "", cx).into_any_element(),
            kit::group(t!("Barra de menús"), None, vec![
                kit::row(t!("Porcentaje de uso"), t!("Del modelo que usarás en el próximo mensaje."), None, Some(percent), self.lit("Porcentaje de uso"), cx),
                kit::row(t!("Icono en color"), "", None, Some(colour), self.lit("Icono en color"), cx),
                kit::row(t!("Avisos de reinicio y reserva"), t!("Cuando se renueva una cuota o hay reserva disponible."), None, Some(alerts), self.lit("Avisos de reinicio y reserva"), cx),
                kit::row(t!("Crédito de Claude Duet"), t!("En el panel de uso."), None, Some(duet), self.lit("Crédito de Claude Duet"), cx)], "", cx).into_any_element(),
            kit::group(t!("Volver a ver"), None, vec![
                kit::row(t!("Introducción de inicio"), "", None, Some(splash), self.lit("Introducción de inicio"), cx),
                kit::row(t!("Bienvenida"), t!("Cuentas, permisos y cómo actúa."), None, Some(welcome), self.lit("Bienvenida"), cx),
                kit::row(t!("Splash y bienvenida"), t!("Las dos seguidas, como el primer día."), None, Some(replay_intro), self.lit("Splash y bienvenida"), cx),
            ], "", cx).into_any_element(),
        ]
    }

    fn sounds(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let l = Look::of(cx);
        let prefs = &self.body.prefs;
        let (wake, system) = (prefs.on("wake", false), prefs.on("microphone.system", false));
        let (sounds, heard) = (self.body.chimes.enabled(), self.ear.1.clone());
        let wake_note = if !heard.is_empty() { heard } else if cfg!(windows) { t!("Windows convierte la voz en texto en los servidores de Microsoft.").into() } else { t!("Mantiene el micrófono activo.").into() };
        let wake = kit::switch("wake", wake, window, cx, |room, on, _, _| { room.body.prefs.set("wake", on); if on || room.body.awake_voice().is_some() { let v = room.body.voice(); v.need_wake(on); if room.ear.0 != on { v.toggle(); } } });
        let microphone = kit::menu("mic", "mic", vec![("auto".into(), t!("Del Mac").into()), ("system".into(), t!("El de macOS").into())], if system { "system" } else { "auto" }.into(), cx, |room, _, choice, _| {
            let system = choice == "system";
            room.body.prefs.set("microphone.system", system);
            if let Some(v) = room.body.awake_voice() { v.use_microphone(if system { bruh_voice::Choice::System } else { bruh_voice::Choice::Auto }); }
        });
        let on = kit::switch("sounds", sounds, window, cx, |room, on, _, _| { room.body.chimes.enable(on); if on { room.body.chimes.play(Chime::On); } });
        let touches = kit::switch("touches", self.body.chimes.touches(), window, cx, |room, on, _, _| { room.body.chimes.touch(on); if on { room.body.chimes.play(Chime::Pick); } });
        let style = kit::menu("style", "style", Style::ALL.map(|s| (s.key().into(), s.name().into())).to_vec(), self.body.chimes.style().key().into(), cx, |room, _, choice, cx| {
            room.body.chimes.set_style(Style::of(choice));
            // A few of it in a row, as they are heard in a chat.
            let body = room.body.clone();
            cx.spawn(async move |_, cx| for (chime, rest) in [(Chime::Pick, 350), (Chime::Send, 700), (Chime::Receive, 0)] {
                body.chimes.play(chime);
                cx.background_executor().timer(std::time::Duration::from_millis(rest)).await;
            }).detach();
        });
        let keys = kit::menu("keys", "keys", vec![("mecanico".into(), t!("Mecánico").into()), ("mac".into(), "Mac".into()), ("no".into(), t!("Sin sonido").into())], self.body.chimes.board().map_or("no", |b| b.key()).into(), cx, |room, _, choice, cx| {
            let board = Board::of(choice);
            room.body.chimes.set_board(board);
            // A word of it, as whoever chooses a keyboard tries it.
            if board.is_some() {
                let body = room.body.clone();
                cx.spawn(async move |_, cx| for (key, rest) in [("h", 120), ("o", 95), ("l", 130), ("a", 150), ("space", 110), ("b", 105), ("r", 90), ("u", 120), ("h", 170), ("enter", 0)] {
                    body.chimes.strike(key);
                    cx.background_executor().timer(std::time::Duration::from_millis(rest)).await;
                }).detach();
            }
        });
        let level = self.body.chimes.volume() as f32;
        let slider = Slider::new("volume", level, 0.1..1.0).wide(150.0).colour(crate::scenery::control(cx)).on_change(cx.listener(|room, to: &Slide, _, cx| { room.body.chimes.set_volume(to.value as f64); if to.done { room.body.chimes.play(Chime::Receive); } cx.notify(); })).into_any_element();
        let aloud = self.kept("readAloud", false, window, cx);
        // Heard one by one, not from a menu that closes with each: that is how two of them are told apart.
        let narrow = kit::column(window, 660.0) < 480.0;
        let board = SHOWCASE.iter().map(|(family, all)| {
            div().w_full().px(px(16.0)).py(px(12.0)).flex().when(narrow, |d| d.flex_col()).gap(px(if narrow { 8.0 } else { 16.0 }))
                .child(div().w(px(112.0)).flex_none().h(px(28.0)).flex().items_center().text_size(px(13.0)).child(bruh_lang::tr(family)))
                .child(div().flex_1().min_w_0().flex().flex_wrap().gap(px(8.0)).when(!sounds, |d| d.opacity(0.45)).children(all.iter().map(|&(name, chime)| {
                    kit::button(name, bruh_lang::tr(name), false, cx).on_click(cx.listener(move |room, _, _, _| room.body.chimes.play(chime)))
                }))).into_any_element()
        }).collect();
        let level = div().flex().items_center().gap(px(10.0)).child(crate::symbols::solid("volume", 18.0, 18.0, l.soft)).child(slider).child(crate::symbols::solid("volume-3", 18.0, 18.0, l.soft)).when(!sounds, |d| d.opacity(0.45));
        vec![
            kit::group(t!("Voz"), None, vec![kit::row(t!("Escuchar «Hey Bro»"), wake_note, None, Some(wake), self.lit("Escuchar «Hey Bro»"), cx), kit::row(t!("Leer respuestas en voz alta"), t!("También las de tus agentes."), None, Some(aloud), self.lit("Leer respuestas en voz alta"), cx), kit::row(t!("Micrófono"), t!("El de unos audífonos Bluetooth empeora el sonido de tu música."), None, Some(microphone), self.lit("Micrófono"), cx)], "", cx).into_any_element(),
            kit::group(t!("Sonidos"), None, vec![
                kit::row(t!("Sonidos del chat"), t!("Callan durante una llamada o un dictado."), None, Some(on), self.lit("Sonidos del chat"), cx),
                kit::row(t!("Volumen"), "", None, Some(level.into_any_element()), self.lit("Volumen"), cx),
                kit::row(t!("Estilo de los sonidos"), t!("El teclado y los agentes conservan el suyo."), None, Some(div().when(!sounds, |d| d.opacity(0.45)).child(style).into_any_element()), self.lit("Estilo de los sonidos"), cx),
                kit::row(t!("Toques de la interfaz"), "", None, Some(div().when(!sounds, |d| d.opacity(0.45)).child(touches).into_any_element()), self.lit("Toques de la interfaz"), cx),
                kit::row(t!("Teclado al escribir"), "", None, Some(div().when(!sounds, |d| d.opacity(0.45)).child(keys).into_any_element()), self.lit("Teclado al escribir"), cx),], "", cx).into_any_element(),
            kit::group(t!("Oír los sonidos"), None, board, t!("El de cada agente se elige al editarlo."), cx).into_any_element(),
        ]
    }

    fn live_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let stage = self.kept("live.stage", true, window, cx);
        let prefs = &self.body.prefs;
        let answer = if prefs.text("call.answer") == "chat" { "chat" } else { "live" };
        let voice = Some(prefs.text("call.voice")).filter(|v| !v.is_empty()).unwrap_or(VOICES[0].0.into());
        let credit = prefs.get::<Credit>("call.credit").map(|c| tf!("Quedan {}. ", c.summary())).unwrap_or(t!("Cópialo de phonic.ai/usage. ").into()) + t!("Bruh cuenta cada minuto a $0.07. Si usas Phonic en otro sitio, vuelve a escribirlo.");
        let phonic = self.key_row(mark!("Clave de Phonic"), "phonic", "https://phonic.ai/api-keys", &self.fields.phonic.clone(), cx);
        let gemini = self.key_row(mark!("Clave de Gemini"), "gemini", "https://aistudio.google.com/apikey", &self.fields.gemini.clone(), cx);
        let amount = self.fields.balance.read(cx).value().trim_matches([' ', '$']).replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0);
        let save = kit::button("balance", t!("Guardar"), false, cx).when(amount.is_none(), |b| b.opacity(0.45)).on_click(cx.listener(move |room, _, window, cx| {
            let Some(value) = amount else { return };
            room.body.prefs.set("call.credit", Credit::new(value));
            if let Some((_, call)) = &*room.body.call.lock().unwrap() { call.set_balance(Some(value)); }
            room.fields.balance.update(cx, |f, cx| f.set_value("", window, cx));
            cx.notify();
        }));
        // The money is written from the right: the field itself has to be told.
        let l = Look::of(cx);
        let field = div().w(px(80.0)).h(px(28.0)).flex().items_center().rounded(px(7.0)).bg(l.ink.opacity(0.05)).border_1().border_color(l.ink.opacity(0.12)).text_size(px(12.5))
            .child(bruh_ui::components::plain_input(&self.fields.balance).text_align(TextAlign::Right));
        let balance = div().flex().items_center().gap(px(6.0)).child(field).child(save).into_any_element();
        // In a call the voice cannot be changed.
        let voices = if self.body.call.lock().unwrap().is_some() { div().opacity(0.45).text_size(px(13.0)).child(VOICES.iter().find(|(id, _)| *id == voice).map_or(VOICES[0].1, |v| v.1)).into_any_element() }
            else { kit::menu("voice", "call.voice", VOICES.iter().map(|(id, name)| ((*id).into(), (*name).into())).collect(), voice.into(), cx, |room, key, id, _| room.body.prefs.set(key, id)) };
        let across = if kit::column(window, 660.0) < 440.0 { 1 } else { 2 };
        let answers = [("live", "audio-lines", t!("Voz en vivo"), t!("Habla al momento. Necesita una clave.")), ("chat", "message-circle", t!("El modelo del chat"), t!("El que ya usas al escribir. No necesita clave."))].map(|(key, symbol, title, note)| {
            let on = answer == key;
            kit::choice(key, symbol, title, note, on, l.ink, cx).on_click(cx.listener(move |room, _, _, cx| if !on { room.body.chimes.play(Chime::Pick); room.body.prefs.set("call.answer", key); cx.notify(); })).into_any_element()
        });
        let own = !crate::callcard::in_chat(self);
        let keys = crate::hotkeys::label(crate::hotkeys::Act::Call);
        let hint = if keys.is_empty() { t!("Empieza con el botón de la onda, junto al mensaje.").to_owned() } else { tf!("Empieza con el botón de la onda o con {keys} desde cualquier app, y termina igual.", keys = keys) };
        let places = [(true, "sparkles", t!("Con Bruh, para todo"), t!("Se traga la ventana, sube al centro y habla de toda la app en un chat propio.")), (false, "message-square", t!("En el chat abierto"), t!("Escucha y contesta dentro de esa conversación."))].map(|(his, symbol, title, note)| {
            kit::choice(("call-place", usize::from(his)), symbol, title, note, his == own, l.ink, cx).on_click(cx.listener(move |room, _, _, cx| if his != own { room.body.chimes.play(Chime::Pick); room.body.prefs.set(crate::callcard::PLACE, if his { "own" } else { crate::callcard::CHAT }); cx.notify(); })).into_any_element()
        });
        let phonic_icon = div().size(px(18.0)).flex_none().flex().items_center().justify_center().child(crate::links::bare("Phonic", 18.0, &l)).into_any_element();
        let google_icon = div().size(px(18.0)).flex_none().flex().items_center().justify_center().child(crate::links::bare("Google", 16.0, &l)).into_any_element();
        vec![
            kit::section(t!("Dónde se habla"), None, kit::cards(across, places.into()), &hint, cx).into_any_element(),
            kit::section(t!("Quién contesta"), None, kit::cards(across, answers.into()), t!("Si la voz en vivo no puede, contesta el modelo del chat."), cx).into_any_element(),
            kit::group_icon("Phonic", phonic_icon, None, vec![phonic, kit::row(t!("Saldo de Phonic"), credit, None, Some(balance), self.lit("Saldo de Phonic"), cx), kit::row(t!("Voz en Phonic"), "", None, Some(voices), self.lit("Voz en Phonic"), cx)], t!("Es la que se usa primero. Phonic guarda las charlas."), cx).into_any_element(),
            kit::group_icon("Gemini", google_icon, None, vec![gemini], t!("Entra cuando a Phonic le quedan $2. Google puede usar y revisar lo que recibe gratis, así que Gemini no busca en tus archivos."), cx).into_any_element(),
            kit::group(t!("En pantalla"), None, vec![kit::row(t!("Subir bajo el notch"), t!("Bruh se pone arriba al centro y escribe debajo."), None, Some(stage), self.lit("Subir bajo el notch"), cx)], "", cx).into_any_element(),
        ]
    }
    /// One key: it can be saved or removed, never shown.
    fn key_row(&mut self, title: &'static str, name: &'static str, page: &'static str, field: &Entity<InputState>, cx: &mut Context<Self>) -> AnyElement {
        let has = self.body.vault.has(name);
        let typed = !field.read(cx).value().trim().is_empty();
        let field = field.clone();
        let control = if has {
            kit::button(("drop", name.len()), t!("Quitar"), true, cx).on_click(cx.listener(move |room, _, _, cx| { let done = room.body.vault.save(name, None); room.say(done, cx); })).into_any_element()
        } else {
            let save = field.clone();
            let action = if typed {
                kit::button(("save", name.len()), t!("Guardar"), false, cx).on_click(cx.listener(move |room, _, window, cx| {
                    let value = save.read(cx).value().trim().to_string();
                    let done = room.body.vault.save(name, Some(&value));
                    if done.is_ok() { save.update(cx, |f, cx| f.set_value("", window, cx)); }
                    room.say(done, cx);
                })).into_any_element()
            } else {
                div().id(("make", name.len())).child(kit::button(("make-key", name.len()), t!("Crear…"), false, cx).on_click(move |_, _, cx| cx.open_url(page)))
                    .says(t!("Crear una clave"), "").into_any_element()
            };
            div().flex().items_center().gap(px(6.0)).child(kit::field(&field, 150.0, cx)).child(action).into_any_element()
        };
        kit::row(bruh_lang::tr(title), if has { t!("Guardada en el llavero.") } else { t!("Se guarda en el llavero y no se vuelve a mostrar.") }, None, Some(control), self.lit(title), cx)
    }
}

impl Room {
    fn keys_page(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let everywhere = EVERYWHERE.iter().map(|&act| self.hotkey_row(act, cx)).collect();
        let inside = INSIDE.iter().map(|&act| self.hotkey_row(act, cx)).collect();
        vec![kit::group(t!("Desde cualquier app"), None, everywhere, "", cx).into_any_element(), kit::group(t!("En el chat"), None, inside, t!("Pulsa unas teclas para cambiarlas. ⌫ las quita y Esc lo deja como estaba."), cx).into_any_element()]
    }
    /// What the keys do, the keys, and the way back to the original ones once they are others.
    pub(super) fn hotkey_row(&mut self, act: Act, cx: &mut Context<Self>) -> AnyElement {
        let l = Look::of(cx);
        let recording = self.parts.sides.nav.recording.as_ref().filter(|r| r.act == act);
        let note = match recording { Some(r) => r.said.clone().unwrap_or_default(), None if act.everywhere() && crate::float::keys::taken(act) => bruh_lang::tr(TAKEN).into(), None => String::new() };
        let on = recording.is_some();
        let shown = hotkeys::shown(act).map(|k| k.caps());
        let caps = tap(SharedString::from(format!("keys {act:?}")), move |p, _, cx| {
            let d = div().h(px(28.0)).px(px(3.0)).flex().items_center().justify_center().rounded(px(8.0)).bg(l.ink.opacity(if p.held { 0.10 } else { 0.05 * p.light }));
            if on { return d.px(px(10.0)).bg(l.ink.opacity(0.06)).border_1().border_color(kit::accent(cx).opacity(0.8)).text_size(px(12.0)).text_color(l.soft).child(t!("Pulsa las teclas…")); }
            d.child(match &shown { Some(caps) => kit::caps(caps, cx), None => div().px(px(7.0)).text_size(px(12.0)).text_color(l.soft).child(t!("Añadir")).into_any_element() })
        }).says(if on { t!("Cancelar") } else { t!("Cambiar") }, "").on_click(cx.listener(move |room, _, _, cx| if on { room.parts.sides.nav.recording = None; cx.notify() } else { room.record(act, cx) }));
        let back = hotkeys::own(act).then(|| tap(SharedString::from(format!("original {act:?}")), move |p, _, _| div().size(px(24.0)).flex().items_center().justify_center().rounded_full().bg(l.ink.opacity(0.10 * p.light)).child(glyph("undo-2", 14.0 * p.scale, l.soft)))
            .says(t!("Volver a la original"), "").on_click(cx.listener(move |room, _, _, cx| {
                // It may be of another one by now.
                match hotkeys::back(act) { Some(why) => { room.record(act, cx); if let Some(r) = &mut room.parts.sides.nav.recording { r.said = Some(why); } } None => room.key(act, Choice::Original, cx) }
            })));
        kit::row(act.name(), note, None, Some(div().flex().items_center().gap(px(4.0)).children(back).child(caps).into_any_element()), act == Act::Capture && self.lit("Adjuntar la ventana activa"), cx)
    }
    pub fn record(&mut self, act: Act, cx: &mut Context<Self>) {
        // The one before goes first: letting go of it gives the keys back.
        self.parts.sides.nav.recording = None;
        let me = cx.weak_entity();
        self.parts.sides.nav.recording = Some(Recording::new(act, cx, move |keys, cx| {
            // Out of the turn that heard them: this lets go of who hears.
            let me = me.clone();
            cx.defer(move |cx| { let _ = me.update(cx, |room, cx| room.recorded(act, keys, cx)); });
        }));
        cx.notify();
    }
    pub fn recorded(&mut self, act: Act, keys: Keys, cx: &mut Context<Self>) {
        let alone = !(keys.cmd || keys.ctrl || keys.alt || keys.shift);
        if alone && keys.key == "escape" { self.parts.sides.nav.recording = None; return cx.notify(); }
        if alone && ["backspace", "delete"].contains(&keys.key.as_str()) { return self.key(act, Choice::None, cx); }
        match keys.refused(act) {
            Some(why) => { if let Some(r) = &mut self.parts.sides.nav.recording { r.said = Some(why); } cx.notify() }
            None => self.key(act, Choice::These(keys), cx),
        }
    }
    fn key(&mut self, act: Act, choice: Choice, cx: &mut Context<Self>) {
        self.parts.sides.nav.recording = None;
        hotkeys::choose(act, choice, &self.body.prefs, cx);
        cx.notify();
        // Whether another app has them is known once the system is asked, in the next turn of his clock.
        if act.everywhere() { cx.spawn(async move |this, cx| for wait in [250, 1000] { cx.background_executor().timer(std::time::Duration::from_millis(wait)).await; let _ = this.update(cx, |_, cx| cx.notify()); }).detach(); }
    }
}

/// The sounds worth telling apart, by where they are heard.
const SHOWCASE: [(&str, &[(&str, Chime)]); 6] = [
    (mark!("Conversación"), &[(mark!("Enviar"), Chime::Send), (mark!("En cola"), Chime::Queue), (mark!("Respuesta lista"), Chime::Receive), (mark!("Detener"), Chime::Stop), (mark!("Reaccionar"), Chime::React), (mark!("Adjuntar"), Chime::Attach), (mark!("Bifurcar"), Chime::Fork)]),
    (mark!("Agentes"), &[(mark!("Un agente terminó"), Chime::Agent(Timbre::Kalimba)), (mark!("Salen los subagentes"), Chime::Team), (mark!("Un subagente respondió"), Chime::Part), (mark!("Comando ejecutado"), Chime::Ran), (mark!("Necesita tu permiso"), Chime::Ask), (mark!("Permitir"), Chime::Allow), (mark!("No permitir"), Chime::Deny), (mark!("Creación terminada"), Chime::Made)]),
    (mark!("Avisos"), &[(mark!("Aviso de Bruh"), Chime::Notice), (mark!("Algo falló"), Chime::Fail), (mark!("Temporizador"), Chime::Timer), (mark!("Teléfono conectado"), Chime::Link)]),
    (mark!("Voz"), &[(mark!("Empieza la llamada"), Chime::Call), (mark!("Termina la llamada"), Chime::Hang), (mark!("Micrófono abierto"), Chime::Listen), (mark!("Dictado listo"), Chime::Heard)]),
    (mark!("Interfaz"), &[(mark!("Abrir"), Chime::Open), (mark!("Cerrar"), Chime::Close), (mark!("Cambiar de página"), Chime::Page), (mark!("Elegir"), Chime::Pick), (mark!("Tocar"), Chime::Tap), (mark!("Activar"), Chime::On), (mark!("Desactivar"), Chime::Off), (mark!("Copiar"), Chime::Copy), (mark!("Borrar"), Chime::Erase), (mark!("Deshacer"), Chime::Undo), (mark!("Archivar"), Chime::Archive), (mark!("Restaurar"), Chime::Restore), (mark!("Fijar"), Chime::Pin), (mark!("Soltar"), Chime::Unpin), (mark!("Buscar"), Chime::Search), (mark!("Mostrar panel"), Chime::Unfold), (mark!("Ocultar panel"), Chime::Fold)]),
    (mark!("Bruh y teclado"), &[(mark!("Bruh se oculta"), Chime::Hide), (mark!("Bruh vuelve"), Chime::Show), (mark!("Tecla mecánica"), Chime::Key(Board::Mechanical, b'a')), (mark!("Tecla del Mac"), Chime::Key(Board::Laptop, b'a'))]),
];

/// Segmented selector for Regular vs Duotone Phosphor icons with a gliding active pill and live weight previews.
fn icon_style_picker(window: &mut Window, cx: &mut Context<Room>) -> AnyElement {
    use crate::symbols::{Style, Weight};
    let l = Look::of(cx);
    let now = crate::symbols::style();
    let slide = crate::feel::follow("icon-style-slide", if now == Style::Duotone { 1.0 } else { 0.0 }, crate::feel::glide(), window, cx);
    let seg_w = 88.0f32;
    let gap = 2.0f32;
    let pill = div().absolute().top(px(2.0)).left(px(2.0 + slide * (seg_w + gap))).w(px(seg_w)).h(px(24.0)).rounded(px(6.0)).bg(l.ink.opacity(0.11));
    let option = |id: &'static str, style: Style, weight: Weight, label: &'static str, cx: &mut Context<Room>| {
        let on = now == style;
        tap(id, move |p, _, _| {
            let ink = if on { l.ink } else { crate::feel::tint(l.soft, l.ink, p.light) };
            div().size_full().flex().items_center().justify_center().gap(px(5.0)).rounded(px(6.0))
                .when(!on, |d| d.bg(l.ink.opacity(0.05 * p.light)))
                .text_size(px(12.5 * p.scale)).font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(ink)
                .child(crate::symbols::icon("palette").weight(weight).size(px(16.0 * p.scale)).text_color(ink))
                .child(label)
        }).w(px(seg_w)).h(px(24.0)).on_click(cx.listener(move |room, _, _, cx| {
            if crate::symbols::style() == style { return; }
            room.body.chimes.play(Chime::Pick);
            crate::typing::touch::align();
            room.body.prefs.set("iconStyle", style.key());
            crate::symbols::set_style(style);
            cx.refresh_windows();
        }))
    };
    div().relative().h(px(28.0)).p(px(2.0)).flex().items_center().gap(px(gap)).rounded(px(8.0)).bg(l.ink.opacity(0.055))
        .child(pill)
        .child(option("icons-regular", Style::Regular, Weight::Regular, t!("Normal"), cx))
        .child(option("icons-duotone", Style::Duotone, Weight::Duotone, "Duotone", cx))
        .into_any_element()
}
