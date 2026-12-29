//! Each page of the welcome, and its foot.
use super::*;

impl Onboarding {
    pub(super) fn render_hero_stage(&self, card_w: f32, dark: bool, cx: &mut Context<Self>) -> AnyElement {
        let fig_left = (card_w - FIGURE_W) * 0.5;
        let fig_top = (HERO_H_WELCOME - FIGURE_H) * 0.5 + 14.0;
        let tab_top = (HERO_H_WELCOME - TAB_PANEL.1) * 0.5;

        let mode_label = match self.hero_phase {
            MorphPhase::NotchPeek | MorphPhase::NotchHold | MorphPhase::ToNotch | MorphPhase::FromNotch => {
                t!("Notch lateral")
            }
            MorphPhase::Humanoid | MorphPhase::Waiting => t!("Probar transición"),
        };
        let morph_pill = hero_pill("onboarding-morph-btn", Some("panel-right"), mode_label, dark)
            .aria_label(t!("Probar transición"))
            .on_click(cx.listener(|me, _, _, cx| me.trigger_morph(cx)));

        div()
            .id("onboarding-hero-stage")
            .size_full()
            .relative()
            .when_some(self.hero_figure.clone(), |d, fig| {
                d.child(
                    div()
                        .id("onboarding-humanoid")
                        .absolute()
                        .left(px(fig_left))
                        .top(px(fig_top))
                        .w(px(FIGURE_W))
                        .h(px(FIGURE_H))
                        .cursor_pointer()
                        .on_click(cx.listener(|me, _, _, cx| me.trigger_morph(cx)))
                        .child(img(ImageSource::Render(fig)).size_full()),
                )
            })
            .when_some(self.hero_rain.clone(), |d, rain| {
                d.child(img(ImageSource::Render(rain)).absolute().inset_0().size_full())
            })
            .when_some(self.hero_tab.clone(), |d, tab| {
                d.child(
                    div()
                        .id("onboarding-side-notch")
                        .absolute()
                        .right_0()
                        .top(px(tab_top))
                        .w(px(TAB_PANEL.0))
                        .h(px(TAB_PANEL.1))
                        .cursor_pointer()
                        .on_click(cx.listener(|me, _, _, cx| me.trigger_morph(cx)))
                        .child(img(ImageSource::Render(tab)).size_full()),
                )
            })
            .child(div().absolute().top(px(14.0)).left(px(16.0)).child(morph_pill))
            .into_any_element()
    }

    pub(super) fn render_step_badge(&self) -> AnyElement {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .pt(px(6.0))
            .when_some(self.hero_mini.clone(), |d, mini| {
                d.child(img(ImageSource::Render(mini)).w(px(MINI_W)).h(px(MINI_H)))
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_page(
        &mut self,
        page: usize,
        dark: bool,
        ink: Hsla,
        soft: Hsla,
        row_bg: Hsla,
        row_hover: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match page {
            0 => self.page_hello(dark, ink, soft, cx),
            ACCOUNTS => self.page_accounts(dark, ink, soft, row_bg, cx),
            STYLE => self.page_style(dark, ink, soft, row_bg, row_hover, cx),
            _ => self.page_ready(dark, ink, soft, row_bg, row_hover, cx),
        }
    }

    pub(super) fn page_hello(&self, dark: bool, ink: Hsla, soft: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let cta = self.primary_cta("onboarding-start", t!("Empezar"), true, true, dark, cx);
        div()
            .w_full()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(10.0))
            .text_center()
            .child(
                div()
                    .text_size(px(26.0))
                    .line_height(px(32.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(t!("Hola, soy Bruh")),
            )
            .child(
                div()
                    .max_w(px(400.0))
                    .text_size(px(14.0))
                    .line_height(px(20.0))
                    .text_color(soft)
                    .child(t!("Vivo en tu pantalla. Hablo contigo, controlo tus apps, pongo tu música y escribo por ti.")),
            )
            .child(div().pt(px(14.0)).child(cta))
            .into_any_element()
    }

    /// Quick initial visual setup — System/Light/Dark theme, live starting chat backdrop,
    /// edge hideout («Desde el borde») and core preferences, persisted immediately.
    pub(super) fn page_style(
        &self,
        dark: bool,
        ink: Hsla,
        soft: Hsla,
        row_bg: Hsla,
        row_hover: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let choice = super::super::kept(cx).choice;

        // 1. The theme, as the little windows of Settings, over the background that is chosen.
        let chosen = QUICK_BACKDROPS.iter().position(|b| *b == choice.backdrop);
        let small = [0, 1].map(|night| chosen.and_then(|at| self.places[at][night].clone()).map(ImageSource::Render));
        let scheme_row = div()
            .w_full()
            .px(px(14.0))
            .py(px(10.0))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(14.0))
            .bg(row_bg)
            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(t!("Tema")))
            .child(looks::theme_cards(self.body.clone(), small, cx));

        // 2. The backgrounds, each as it is seen in the chat (updates the blurred initial app live!).
        let cards: Vec<AnyElement> = QUICK_BACKDROPS
            .into_iter()
            .enumerate()
            .map(|(at, backdrop)| self.backdrop_card(at, backdrop, choice.backdrop == backdrop, dark, ink, cx))
            .collect();
        let mut backdrop_row = div()
            .w_full()
            .px(px(14.0))
            .py(px(10.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .rounded(px(14.0))
            .bg(row_bg)
            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(t!("Fondo del chat")));
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let line = cards.by_ref().take(if self.narrow { 3 } else { 6 });
            backdrop_row = backdrop_row.child(div().w_full().flex().gap(px(8.0)).children(line.map(|c| div().flex_1().min_w_0().child(c))));
        }

        // 3. Edge hideout («Desde el borde»: Pestaña lateral / Notch / Barra de menú), concentric segmented track.
        let hideout_now = self.hideout.clone();
        let hideout_opts = [
            ("tab", t!("Pestaña lateral")),
            ("notch", t!("Notch")),
            ("bar", t!("Barra de menú")),
        ]
        .map(|(key, label)| {
            let active = hideout_now == key;
            tap(("onb-hideout", key.len()), move |p, _, _| {
                let (bg, text, shadows) = if active {
                    if dark {
                        (white().opacity(0.14), Hsla::from(rgb(0xf2f2f2)), vec![])
                    } else {
                        (white(), Hsla::from(rgb(0x141414)), vec![shadow(0.08, 3.0, 1.0)])
                    }
                } else {
                    (ink.opacity(0.05 * p.light), tint(soft, ink, p.light * 0.6), vec![])
                };
                div()
                    .h(px(26.0))
                    .px(px(10.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(7.0))
                    .bg(bg)
                    .shadow(shadows)
                    .text_size(px(12.0))
                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                    .text_color(text)
                    .child(label)
            })
            .h(px(26.0))
            .on_click(cx.listener(move |me, _, _, cx| me.choose_hideout(key, cx)))
        });

        let edge_row = div()
            .w_full()
            .h(px(52.0))
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .rounded(px(14.0))
            .bg(row_bg)
            .child(div().w(px(22.0)).flex().justify_center().child(glyph("panel-right", 17.0, ink.opacity(0.84))))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.0))
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(t!("Desde el borde")))
                    .child(div().text_size(px(12.0)).text_color(soft).truncate().child(t!("Al ocultarlo, vuelve desde aquí."))),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(2.0))
                    .p(px(3.0))
                    .rounded(px(10.0))
                    .bg(if dark { white().opacity(0.06) } else { black().opacity(0.05) })
                    .children(hideout_opts),
            );

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .child(heading(t!("Personaliza Bruh"), t!("Elige tema, fondo inicial y cómo vuelve Bruh desde el borde."), ink, soft))
            .child(div().w_full().flex().flex_col().gap(px(8.0)).child(scheme_row).child(backdrop_row).child(edge_row))
            .child(self.page_manners(dark, ink, soft, row_bg, row_hover, cx))
            .into_any_element()
    }

    /// A background in small: the landscape itself, or the colour with the engraving that is seen over it.
    pub(super) fn backdrop_card(&self, at: usize, backdrop: Backdrop, on: bool, dark: bool, ink: Hsla, cx: &mut Context<Self>) -> AnyElement {
        let plain = if dark { [0x262626, 0x1b1b1b] } else { [0xffffff, 0xf2f2f2] };
        let [top, foot] = backdrop.wash(dark).or_else(|| backdrop.place().map(|p| [p.ground(dark); 2])).unwrap_or(plain);
        let picture = match backdrop.place() {
            Some(_) => self.places[at][usize::from(dark)].clone(),
            None => self.engraved.as_ref().map(|e| e.1.clone()),
        };
        let face = looks::square(div().relative().w_full().rounded(px(8.0)).overflow_hidden(), LOOK.0 / LOOK.1)
            .bg(linear_gradient(180.0, linear_color_stop(place::hsla(top), 0.0), linear_color_stop(place::hsla(foot), 1.0)))
            .children(picture.map(|i| img(ImageSource::Render(i)).absolute().size_full().rounded(px(8.0)).object_fit(ObjectFit::Cover)))
            .child(div().absolute().inset_0().rounded(px(8.0)).border_1().border_color(ink.opacity(0.10)));
        div()
            .id(("onb-backdrop", at))
            .aria_label(backdrop.title())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(3.0))
            .cursor_pointer()
            .child(looks::ringed(backdrop.key().into(), on, 11.0, 1.0, face, cx))
            .child(looks::name_under(backdrop.title(), on, cx))
            .active(|s| s.opacity(0.82))
            .on_click(cx.listener(move |me, _, window, cx| if !on { me.choose_backdrop(backdrop, window, cx) }))
            .into_any_element()
    }

    pub(super) fn page_accounts(
        &self,
        dark: bool,
        ink: Hsla,
        soft: Hsla,
        row_bg: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ready = self.accounts.iter().filter(|a| **a == Account::Ready).count();
        let summary: SharedString = match ready {
            1 => t!("Ya puedo pensar con una de tus cuentas. Con esa basta.").into(),
            0 if self.accounts.contains(&Account::Checking) => accounts_status(&self.accounts),
            0 => t!("Necesito al menos una. Uso tu propia sesión, nunca tu contraseña.").into(),
            n => tf!("Ya puedo pensar con {n} de tus cuentas. Con una basta.", n = n).into(),
        };
        let mut order: Vec<_> = CLIENTS.into_iter().enumerate().collect();
        order.sort_by_key(|(at, _)| self.accounts[*at].rank());

        let rows: Vec<AnyElement> = order
            .chunks(2)
            .map(|pair| {
                let cells = pair.iter().map(|&(at, client)| {
                    let state = self.accounts[at];
                    let end: AnyElement = match state {
                        Account::Ready => tick(18.0, dark).into_any_element(),
                        Account::Checking => spokes(beat::turn(1.0), soft).into_any_element(),
                        Account::SignedOut => action_pill(("onb-enter", at), t!("Entrar"), ink)
                            .says(tf!("Entrar en {}", client.name()), "")
                            .on_click(cx.listener(move |me, _, _, _| {
                                if !crate::clients::open_sign_in(client) {
                                    me.body.chimes.play(Chime::Fail);
                                }
                            }))
                            .into_any_element(),
                        Account::Missing => action_pill(("onb-how", at), t!("Ver cómo"), ink)
                            .says(t!("Ver instrucciones"), "")
                            .on_click(move |_, _, cx| cx.open_url(client.website()))
                            .into_any_element(),
                    };
                    let labels = div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(1.0))
                        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(client.name()))
                        .when(state != Account::Checking, |d| {
                            d.child(div().text_size(px(12.0)).text_color(soft).truncate().child(state.note()))
                        });
                    div()
                        .flex_1()
                        .min_w_0()
                        .h(px(50.0))
                        .px(px(13.0))
                        .flex()
                        .items_center()
                        .gap(px(10.0))
                        .rounded(px(12.0))
                        .bg(row_bg)
                        .child(div().w(px(22.0)).flex().justify_center().child(client_mark(client, ink)))
                        .child(labels)
                        .child(end)
                });
                div()
                    .w_full()
                    .flex()
                    .gap(px(8.0))
                    .children(cells)
                    .when(pair.len() == 1, |d| d.child(div().flex_1().min_w_0().px(px(13.0))))
                    .into_any_element()
            })
            .collect();

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(heading(t!("Conecta tu cuenta"), summary, ink, soft))
            .child(div().w_full().flex().flex_col().gap(px(8.0)).children(rows))
            .into_any_element()
    }

    pub(super) fn page_manners(
        &self,
        dark: bool,
        ink: Hsla,
        soft: Hsla,
        row_bg: Hsla,
        row_hover: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let access = self.body.hands.trust().access();
        let why = match access {
            Access::Full => t!("Solo pregunto antes de pagar."),
            Access::Auto => t!("Solo pregunto antes de borrar, enviar o pagar."),
            Access::Ask => t!("Pregunto antes de usar cada app y cada comando."),
        };
        let colours = if self.adaptive() {
            t!("Cada expresión tiene sus colores.")
        } else {
            t!("Me quedo con el color que elegiste.")
        };
        let accent = super::super::kept(cx)
            .choice
            .backdrop
            .accent(dark)
            .map(place::hsla)
            .unwrap_or_else(|| rgb(if dark { 0x0a84ff } else { 0x007aff }).into());
        let switches = [
            (0, if access == Access::Full { "shield-alert" } else { "circle-check" }, if access == Access::Full { t!("Acceso total") } else { t!("Automático") }, why),
            (1, if cfg!(windows) { "volume-2" } else { "speaker.wave.2.fill" }, t!("Sonidos"), t!("Al enviar, al terminar y cuando te necesito.")),
            (2, "palette", t!("Cambiar de color con mi ánimo"), colours),
        ];

        let mut group = div()
            .w_full()
            .rounded(px(14.0))
            .bg(row_bg)
            .overflow_hidden()
            .flex()
            .flex_col();

        let many = switches.len();
        for (i, (at, sym, name, desc)) in switches.into_iter().enumerate() {
            let on = match at {
                0 => access != Access::Ask,
                1 => self.body.chimes.enabled(),
                _ => self.adaptive(),
            };
            let knob = self.knobs[at].value();
            if i > 0 {
                group = group.child(div().w_full().pl(px(48.0)).pr(px(14.0)).child(div().w_full().h(px(1.0)).bg(ink.opacity(0.06))));
            }
            group = group.child(
                tap(("onb-manner", at), move |p, _, _| {
                    crate::look::ends(div(), i == 0, i + 1 == many, 14.0)
                        .w_full()
                        .h(px(54.0))
                        .px(px(14.0))
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .bg(if p.light > 0.01 { row_hover.opacity(p.light * 0.75) } else { transparent_black() })
                        .child(div().w(px(22.0)).flex().justify_center().child(glyph(sym, 17.0, ink.opacity(0.84))))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(1.0))
                                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(name))
                                .child(div().text_size(px(12.0)).text_color(soft).truncate().child(desc)),
                        )
                        .child(switch_control(knob, accent, dark))
                })
                .w_full()
                .h(px(54.0))
                .aria_label(SharedString::from(tf!(
                    "{name}, {state}",
                    name = name,
                    state = if on { t!("activado") } else { t!("desactivado") }
                )))
                .on_click(cx.listener(move |me, _, _, cx| me.switch(at, cx))),
            );
        }

        div()
            .w_full()
            .pt(px(6.0))
            .pb(px(16.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(div().pl(px(2.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(soft).child(t!("A tu manera")))
            .child(group)
            .into_any_element()
    }

    pub(super) fn page_ready(
        &self,
        dark: bool,
        ink: Hsla,
        soft: Hsla,
        row_bg: Hsla,
        row_hover: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let choices = [
            (FirstAction::Document, "file-text", t!("Resume un documento"), t!("Elige un archivo para adjuntarlo al chat.")),
            (FirstAction::Music, "music", t!("Pon algo de música"), t!("Puedes cambiar el estilo antes de enviar.")),
            (FirstAction::Screen, "monitor", t!("Mira mi pantalla"), t!("Al enviar, necesitaré permiso para ver tu ventana.")),
        ];
        let well_bg = if dark { white().opacity(0.075) } else { white() };
        let rows = choices.into_iter().enumerate().map(|(i, (action, symbol, title, note))| {
            tap(("onboarding-action", i), move |p, _, _| {
                let well = div()
                    .flex_none()
                    .size(px(36.0))
                    .rounded(px(10.0))
                    .bg(well_bg)
                    .when(!dark, |d| d.shadow(vec![shadow(0.05, 3.0, 1.0)]))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph(symbol, 18.0, ink.opacity(0.88)));
                div()
                    .w_full()
                    .h(px(62.0))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(14.0))
                    .rounded(px(14.0))
                    .bg(tint(row_bg, row_hover, p.light))
                    .child(well)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(ink).child(title))
                            .child(div().text_size(px(12.0)).text_color(soft).child(note)),
                    )
                    .child(glyph("chevron-right", 14.0, tint(soft, ink, p.light)))
            })
            .w_full()
            .h(px(62.0))
            .aria_label(title)
            .on_click(cx.listener(move |me, _, window, cx| me.begin(Some(action), window, cx)))
        }).collect::<Vec<_>>();
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .child(heading(t!("¿Hacemos algo juntos?"), t!("Elige una idea. Te dejo el mensaje listo para revisar."), ink, soft))
            .child(div().w_full().flex().flex_col().gap(px(8.0)).children(rows))
            .into_any_element()
    }

    pub(super) fn render_footer(
        &self,
        dark: bool,
        ink: Hsla,
        soft: Hsla,
        row_bg: Hsla,
        row_hover: Hsla,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let dots = div().flex().items_center().justify_center().gap(px(6.0)).children(self.dots.map(|d| {
            let w = d.value();
            let active = ((w - 6.0) / 14.0).clamp(0.0, 1.0);
            div()
                .w(px(w))
                .h(px(6.0))
                .rounded_full()
                .bg(ink.opacity(0.20 + 0.68 * active))
        }));

        if self.page == 0 {
            return div().w_full().flex().items_center().justify_center().child(dots).into_any_element();
        }

        let back_btn = tap("onboarding-back", move |p, _, _| {
            div()
                .h(px(36.0))
                .px(px(18.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(tint(row_bg, row_hover, p.light))
                .text_color(tint(ink.opacity(0.84), ink, p.light))
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .child(t!("Atrás"))
        })
        .h(px(36.0))
        .aria_label(t!("Atrás"))
        .on_click(cx.listener(|me, _, _, cx| me.back(cx)));

        let checking = self.page == ACCOUNTS && !self.accounts.contains(&Account::Ready) && self.accounts.contains(&Account::Checking);
        let next_label = match self.page {
            ACCOUNTS if checking => t!("Comprobando…"),
            ACCOUNTS if !self.accounts.contains(&Account::Ready) => t!("Reintentar"),
            ACTIONS => t!("Explorar por mi cuenta"),
            _ => t!("Continuar"),
        };
        let next_btn = if checking {
            div()
                .id("onboarding-next")
                .h(px(36.0))
                .px(px(18.0))
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .rounded_full()
                .bg(row_bg)
                .text_color(soft)
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .child(next_label)
                .into_any_element()
        } else {
            self.primary_cta("onboarding-next", next_label, true, false, dark, cx).into_any_element()
        };

        div()
            .relative()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .when(!self.narrow, |d| d.child(div().absolute().left_0().right_0().flex().justify_center().child(dots)))
            .child(back_btn)
            .child(next_btn)
            .into_any_element()
    }

    /// Keycap-finished primary CTA (portfolio button finish: subtle vertical surface gradient,
    /// crisp hairline edge, tight weight shadows — never a neon glow halo).
    pub(super) fn primary_cta(
        &self,
        id: &'static str,
        label: &'static str,
        enabled: bool,
        hero: bool,
        dark: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let height = if hero { 38.0 } else { 36.0 };
        let pad_x = if hero { 26.0 } else { 20.0 };
        let font = if hero { 14.0 } else { 13.0 };
        tap(id, move |p, _, _| {
            let (bg, border, fg, shadows) = if dark {
                (
                    linear_gradient(
                        180.0,
                        linear_color_stop(Hsla::from(rgb(0xffffff)).opacity(1.0 - 0.05 * p.light), 0.0),
                        linear_color_stop(Hsla::from(rgb(0xededeb)).opacity(1.0 - 0.05 * p.light), 1.0),
                    ),
                    white().opacity(0.24),
                    Hsla::from(rgb(0x141414)),
                    vec![
                        BoxShadow {
                            color: white().opacity(0.95),
                            offset: point(px(0.0), px(1.0)),
                            blur_radius: px(0.0),
                            spread_radius: px(0.0),
                            inset: true,
                        },
                        shadow(0.24, 2.0, 1.0),
                        shadow(0.34, 9.0, 3.0),
                    ],
                )
            } else {
                (
                    linear_gradient(
                        180.0,
                        linear_color_stop(Hsla::from(rgb(if p.light > 0.2 { 0x353534 } else { 0x2d2d2c })), 0.0),
                        linear_color_stop(Hsla::from(rgb(if p.light > 0.2 { 0x222221 } else { 0x1a1a19 })), 1.0),
                    ),
                    Hsla::from(rgb(0x141413)),
                    Hsla::from(rgb(0xf4f4f2)),
                    vec![
                        BoxShadow {
                            color: white().opacity(0.11),
                            offset: point(px(0.0), px(1.0)),
                            blur_radius: px(0.0),
                            spread_radius: px(0.0),
                            inset: true,
                        },
                        shadow(0.10, 1.5, 1.0),
                        shadow(0.18, 7.0, 2.5),
                    ],
                )
            };
            div()
                .h(px(height))
                .px(px(pad_x))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .bg(bg)
                .border(px(0.5))
                .border_color(border)
                .shadow(shadows)
                .opacity(if enabled { 1.0 } else { 0.55 })
                .text_color(fg)
                .text_size(px(font))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label)
        })
        .h(px(height))
        .aria_label(label)
        .on_click(cx.listener(|me, _, window, cx| me.next(window, cx)))
    }
}
