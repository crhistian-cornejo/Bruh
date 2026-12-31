use bruh_lang::t;
use bruh_ui::{components::Tabs, theme::Look};
use gpui::{prelude::*, *};

struct Project {
    view: usize,
}

impl Render for Project {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let tabs =
            Tabs::new("view", [t!("Resumen"), t!("Actividad"), t!("Archivos")], self.view).on_change(cx.listener(|project, view: &usize, _, cx| {
                project.view = *view;
                cx.notify();
            }));

        div().size_full().flex().items_center().justify_center().bg(look.paper).text_color(look.ink).child(div().w(px(300.0)).child(tabs))
    }
}

fn main() {
    gpui_platform::application().run(|cx| {
        bruh_lang::set(bruh_lang::system());
        let dark = matches!(cx.window_appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        cx.set_global(Look::new(dark));
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        cx.open_window(WindowOptions::default(), |_, cx| cx.new(|_| Project { view: 0 })).detach();
        cx.activate(true);
    });
}
