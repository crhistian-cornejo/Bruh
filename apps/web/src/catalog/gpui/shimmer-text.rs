use bruh_lang::t;
use bruh_ui::{components::shimmer, theme::Look};
use gpui::{prelude::*, *};

struct Status;

impl Render for Status {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        div().size_full().flex().items_center().justify_center().bg(look.paper).text_color(look.ink).child(shimmer(t!("Pensando…")))
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        bruh_lang::set(bruh_lang::system());
        let dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        cx.set_global(Look::new(dark));
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Status)).detach();
        cx.activate(true);
    });
}
