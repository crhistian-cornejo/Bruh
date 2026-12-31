use bruh_lang::t;
use bruh_ui::{components::Switch, theme::Look};
use gpui::{prelude::*, *};

struct Settings {
    sounds: bool,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let sounds = Switch::new("sounds", self.sounds).colour(look.hue).reached(cx).label(t!("Sonidos")).on_change(cx.listener(
            |settings, on: &bool, _, cx| {
                settings.sounds = *on;
                cx.notify();
            },
        ));

        div().size_full().flex().items_center().justify_center().bg(look.paper).text_color(look.ink).child(sounds)
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        bruh_lang::set(bruh_lang::system());
        let dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        cx.set_global(Look::new(dark));
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Settings { sounds: true })).detach();
        cx.activate(true);
    });
}
